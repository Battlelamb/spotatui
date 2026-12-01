//! ListenBrainz scrobbling off the tracking snapshot: "playing now" when a
//! track starts, one listen once it played long enough. Play time counts only
//! while playing, so a paused or seeked track is not credited for idle time.

use crate::core::app::App;
use crate::infra::listenbrainz::{listen_threshold_ms, Listen};
use crate::infra::media_metadata::{PlaybackItemKind, PlaybackSnapshot};
use crate::infra::network::IoEvent;
use std::time::Duration;

/// The environment variable that overrides `behavior.listenbrainz_token`.
const TOKEN_ENV: &str = "SPOTATUI_LISTENBRAINZ_TOKEN";

#[derive(Default)]
pub(super) struct Scrobbler {
  /// The item being timed: its URI, or its title for a source without one.
  key: Option<String>,
  started_at: i64,
  played_ms: u128,
  submitted: bool,
}

fn token_from(env: Option<String>, config: Option<&str>) -> Option<String> {
  env
    .filter(|token| !token.trim().is_empty())
    .or_else(|| config.map(str::to_string))
    .map(|token| token.trim().to_string())
}

fn listen_of(snapshot: &PlaybackSnapshot, listened_at: Option<i64>) -> Listen {
  let origin_url = snapshot
    .item_uri
    .as_deref()
    .and_then(|uri| uri.strip_prefix("spotify:track:"))
    .map(|id| format!("https://open.spotify.com/track/{id}"));
  Listen {
    artist: snapshot
      .metadata
      .artists
      .iter()
      .map(|artist| artist.trim())
      .collect::<Vec<_>>()
      .join(", "),
    track: snapshot.metadata.title.clone(),
    release: Some(snapshot.metadata.album.clone()),
    duration_ms: snapshot.metadata.duration_ms,
    origin_url,
    listened_at,
  }
}

impl Scrobbler {
  pub(super) fn tick(
    &mut self,
    app: &mut App,
    snapshot: Option<&PlaybackSnapshot>,
    elapsed: Duration,
  ) {
    let token = token_from(
      std::env::var(TOKEN_ENV).ok(),
      app.user_config.behavior.listenbrainz_token.as_deref(),
    );
    let Some(token) = token else {
      return;
    };
    for event in self.observe(snapshot, elapsed, chrono::Utc::now().timestamp()) {
      app.dispatch(match event {
        Scrobble::PlayingNow(listen) => IoEvent::ListenBrainzPlayingNow(token.clone(), listen),
        Scrobble::Listen(listen) => IoEvent::ListenBrainzSubmit(token.clone(), listen),
      });
    }
  }

  /// The pure half: what to send for this tick. `now` is Unix seconds.
  fn observe(
    &mut self,
    snapshot: Option<&PlaybackSnapshot>,
    elapsed: Duration,
    now: i64,
  ) -> Vec<Scrobble> {
    let Some(snapshot) = snapshot.filter(|snapshot| {
      snapshot.item_kind == PlaybackItemKind::Track
        && !snapshot.is_live
        && !snapshot.metadata.title.is_empty()
    }) else {
      return Vec::new();
    };
    let key = snapshot
      .item_uri
      .clone()
      .unwrap_or_else(|| snapshot.metadata.title.clone());
    let mut events = Vec::new();
    if self.key.as_deref() != Some(key.as_str()) {
      *self = Scrobbler {
        key: Some(key),
        started_at: now,
        played_ms: 0,
        submitted: false,
      };
      if snapshot.is_playing {
        events.push(Scrobble::PlayingNow(listen_of(snapshot, None)));
      }
    }
    if snapshot.is_playing {
      self.played_ms += elapsed.as_millis();
    }
    let due = listen_threshold_ms(snapshot.metadata.duration_ms)
      .is_some_and(|threshold| self.played_ms >= threshold);
    if due && !self.submitted {
      self.submitted = true;
      events.push(Scrobble::Listen(listen_of(snapshot, Some(self.started_at))));
    }
    events
  }
}

#[derive(Debug, PartialEq)]
enum Scrobble {
  PlayingNow(Listen),
  Listen(Listen),
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::infra::media_metadata::{PlaybackMetadata, PlaybackSource};

  fn snapshot(uri: &str, duration_ms: u32, playing: bool) -> PlaybackSnapshot {
    PlaybackSnapshot {
      metadata: PlaybackMetadata {
        title: "Song".into(),
        artists: vec!["A".into(), "B".into()],
        album: "Album".into(),
        image_url: None,
        duration_ms,
      },
      item_kind: PlaybackItemKind::Track,
      item_id: None,
      item_uri: Some(uri.into()),
      context_uri: None,
      source: PlaybackSource::NativeContext,
      progress_ms: 0,
      is_playing: playing,
      is_live: false,
      shuffle: false,
      repeat: None,
    }
  }

  #[test]
  fn a_track_is_announced_then_listened_once_after_half_its_length() {
    let mut scrobbler = Scrobbler::default();
    let track = snapshot("spotify:track:abc", 120_000, true);
    let first = scrobbler.observe(Some(&track), Duration::ZERO, 100);
    assert!(matches!(first.as_slice(), [Scrobble::PlayingNow(_)]));
    assert!(scrobbler
      .observe(Some(&track), Duration::from_secs(59), 159)
      .is_empty());
    let due = scrobbler.observe(Some(&track), Duration::from_secs(1), 160);
    match due.as_slice() {
      [Scrobble::Listen(listen)] => {
        assert_eq!(listen.listened_at, Some(100));
        assert_eq!(listen.artist, "A, B");
        assert_eq!(
          listen.origin_url.as_deref(),
          Some("https://open.spotify.com/track/abc")
        );
      }
      other => panic!("expected one listen, got {other:?}"),
    }
    assert!(scrobbler
      .observe(Some(&track), Duration::from_secs(600), 800)
      .is_empty());
  }

  #[test]
  fn paused_time_is_not_play_and_short_or_live_items_never_count() {
    let mut scrobbler = Scrobbler::default();
    let paused = snapshot("spotify:track:abc", 120_000, false);
    assert!(scrobbler
      .observe(Some(&paused), Duration::from_secs(600), 0)
      .is_empty());
    let short = snapshot("spotify:track:short", 20_000, true);
    let events = scrobbler.observe(Some(&short), Duration::from_secs(600), 0);
    assert!(matches!(events.as_slice(), [Scrobble::PlayingNow(_)]));
    let mut live = snapshot("radio:x", 0, true);
    live.is_live = true;
    assert!(scrobbler
      .observe(Some(&live), Duration::from_secs(600), 0)
      .is_empty());
  }

  #[test]
  fn the_environment_wins_over_the_config_and_blank_is_unset() {
    assert_eq!(
      token_from(Some(" env ".into()), Some("cfg")),
      Some("env".into())
    );
    assert_eq!(
      token_from(Some("  ".into()), Some("cfg")),
      Some("cfg".into())
    );
    assert_eq!(token_from(None, None), None);
  }
}
