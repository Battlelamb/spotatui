//! Scrobbling to ListenBrainz: "playing now" on a track change and one
//! listen once a track played half its length or four minutes, the
//! ListenBrainz rule. Opt-in: nothing is sent without a user token.
//!
//! ponytail: ceiling = listens that fail are retried only while this process
//! runs (at most `MAX_PENDING`); upgrade = persist the pending list in the
//! state directory.

use serde_json::{json, Value};
use std::sync::Mutex;

const SUBMIT_URL: &str = "https://api.listenbrainz.org/1/submit-listens";
/// Failed listens kept for the next submission.
const MAX_PENDING: usize = 50;

/// One finished or starting listen, as ListenBrainz takes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Listen {
  pub artist: String,
  pub track: String,
  pub release: Option<String>,
  pub duration_ms: u32,
  /// A Spotify track link, when the item is one.
  pub origin_url: Option<String>,
  /// Unix seconds when the play started; `None` for "playing now".
  pub listened_at: Option<i64>,
}

impl Listen {
  fn payload(&self) -> Value {
    let mut additional = json!({
      "media_player": "spotatui",
      "submission_client": "spotatui",
      "submission_client_version": env!("CARGO_PKG_VERSION"),
    });
    if self.duration_ms > 0 {
      additional["duration_ms"] = json!(self.duration_ms);
    }
    if let Some(url) = &self.origin_url {
      additional["origin_url"] = json!(url);
      additional["music_service"] = json!("spotify.com");
    }
    let mut metadata = json!({
      "artist_name": self.artist,
      "track_name": self.track,
      "additional_info": additional,
    });
    if let Some(release) = self.release.as_ref().filter(|release| !release.is_empty()) {
      metadata["release_name"] = json!(release);
    }
    let mut payload = json!({ "track_metadata": metadata });
    if let Some(at) = self.listened_at {
      payload["listened_at"] = json!(at);
    }
    payload
  }
}

/// The request body for `listens` of one type (`single`, `import` or `playing_now`).
pub fn submission(listen_type: &str, listens: &[Listen]) -> Value {
  json!({
    "listen_type": listen_type,
    "payload": listens.iter().map(Listen::payload).collect::<Vec<_>>(),
  })
}

fn pending() -> &'static Mutex<Vec<Listen>> {
  static PENDING: Mutex<Vec<Listen>> = Mutex::new(Vec::new());
  &PENDING
}

async fn post(token: &str, body: &Value) -> anyhow::Result<()> {
  let response = crate::infra::network::requests::shared_http_client()
    .post(SUBMIT_URL)
    .header("Authorization", format!("Token {token}"))
    .json(body)
    .send()
    .await?;
  let status = response.status();
  anyhow::ensure!(status.is_success(), "ListenBrainz answered {status}");
  Ok(())
}

/// Send a finished listen with any that failed before; keep them on failure.
pub async fn submit_listen(token: &str, listen: Listen) {
  let batch: Vec<Listen> = {
    let mut pending = pending()
      .lock()
      .unwrap_or_else(|poison| poison.into_inner());
    pending.push(listen);
    std::mem::take(&mut *pending)
  };
  let listen_type = if batch.len() == 1 { "single" } else { "import" };
  if let Err(error) = post(token, &submission(listen_type, &batch)).await {
    log::warn!(
      "listenbrainz: {} listen(s) kept for later: {error}",
      batch.len()
    );
    let mut pending = pending()
      .lock()
      .unwrap_or_else(|poison| poison.into_inner());
    let mut kept = batch;
    kept.append(&mut pending);
    let excess = kept.len().saturating_sub(MAX_PENDING);
    kept.drain(..excess);
    *pending = kept;
  }
}

/// Announce the track that started; a failure is only logged.
pub async fn playing_now(token: &str, listen: Listen) {
  if let Err(error) = post(token, &submission("playing_now", &[listen])).await {
    log::debug!("listenbrainz: playing now not sent: {error}");
  }
}

/// The play time after which a track counts: half its length, at most four
/// minutes; `None` for a track under 30 seconds, which never counts.
pub fn listen_threshold_ms(duration_ms: u32) -> Option<u128> {
  (duration_ms >= 30_000).then(|| u128::from(duration_ms / 2).min(240_000))
}

#[cfg(test)]
mod tests {
  use super::*;

  fn listen() -> Listen {
    Listen {
      artist: "Massive Attack".into(),
      track: "Teardrop".into(),
      release: Some("Mezzanine".into()),
      duration_ms: 330_000,
      origin_url: Some("https://open.spotify.com/track/x".into()),
      listened_at: Some(1_700_000_000),
    }
  }

  #[test]
  fn a_single_listen_carries_its_metadata_and_time() {
    let body = submission("single", &[listen()]);
    assert_eq!(body["listen_type"], "single");
    let payload = &body["payload"][0];
    assert_eq!(payload["listened_at"], 1_700_000_000);
    assert_eq!(payload["track_metadata"]["artist_name"], "Massive Attack");
    assert_eq!(payload["track_metadata"]["release_name"], "Mezzanine");
    assert_eq!(
      payload["track_metadata"]["additional_info"]["duration_ms"],
      330_000
    );
  }

  #[test]
  fn playing_now_has_no_time_and_an_empty_album_is_left_out() {
    let mut now = listen();
    now.listened_at = None;
    now.release = Some(String::new());
    let payload = &submission("playing_now", &[now])["payload"][0];
    assert!(payload.get("listened_at").is_none());
    assert!(payload["track_metadata"].get("release_name").is_none());
  }

  #[test]
  fn the_threshold_is_half_the_track_up_to_four_minutes() {
    assert_eq!(listen_threshold_ms(20_000), None);
    assert_eq!(listen_threshold_ms(180_000), Some(90_000));
    assert_eq!(listen_threshold_ms(600_000), Some(240_000));
  }
}
