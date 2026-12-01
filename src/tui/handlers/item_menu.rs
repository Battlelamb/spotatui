//! The item-actions menu (spotify-player's actions popup, ncspot's context
//! menu): every action a track allows, on the hovered row or the playing track.

use super::common_key_events;
use crate::core::action::{Action, OpenTarget};
use crate::core::app::{
  ActiveBlock, AlbumTableContext, App, ArtistBlock, ItemMenu, SearchResultBlock,
};
use crate::core::plugin_api::TrackInfo;
use crate::tui::event::Key;

/// One row of the menu.
#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
  Play,
  PlayNext,
  Queue,
  AddToPlaylist,
  ToggleLike,
  GoToAlbum(String),
  GoToArtist { id: String, name: String },
  Radio,
  CopyLink(String),
  RemoveFromQueue(usize),
}

fn spotify_id(track: &TrackInfo) -> Option<String> {
  track.id.clone().or_else(|| {
    track
      .uri
      .as_deref()?
      .strip_prefix("spotify:track:")
      .map(str::to_string)
  })
}

/// The entries a track allows, in menu order. Pure, so the rules are tested
/// without a terminal.
pub fn entries(track: &TrackInfo, queue_position: Option<usize>) -> Vec<Entry> {
  let mut entries = Vec::new();
  let Some(uri) = track.uri.as_deref() else {
    return entries;
  };
  let radio_stream = uri.starts_with("radio:");
  entries.push(Entry::Play);
  if !radio_stream {
    entries.push(Entry::PlayNext);
    entries.push(Entry::Queue);
  }
  if let Some(id) = spotify_id(track) {
    entries.push(Entry::AddToPlaylist);
    entries.push(Entry::ToggleLike);
    if let Some(album) = track.album_id.clone() {
      entries.push(Entry::GoToAlbum(album));
    }
    for artist in &track.artist_refs {
      if let Some(artist_id) = &artist.id {
        entries.push(Entry::GoToArtist {
          id: artist_id.clone(),
          name: artist.name.clone(),
        });
      }
    }
    entries.push(Entry::Radio);
    entries.push(Entry::CopyLink(format!(
      "https://open.spotify.com/track/{id}"
    )));
  }
  if let Some(position) = queue_position {
    entries.push(Entry::RemoveFromQueue(position));
  }
  entries
}

/// The label of one entry in the active language.
pub fn label(app: &App, entry: &Entry) -> String {
  let popups = &app.strings().popups;
  match entry {
    Entry::Play => popups.item_play.to_string(),
    Entry::PlayNext => popups.item_play_next.to_string(),
    Entry::Queue => popups.item_queue.to_string(),
    Entry::AddToPlaylist => popups.item_add_to_playlist.to_string(),
    Entry::ToggleLike => popups.item_toggle_like.to_string(),
    Entry::GoToAlbum(_) => popups.item_go_to_album.to_string(),
    Entry::GoToArtist { name, .. } => popups.item_go_to_artist(name),
    Entry::Radio => popups.item_radio.to_string(),
    Entry::CopyLink(_) => popups.item_copy_link.to_string(),
    Entry::RemoveFromQueue(_) => popups.item_remove_from_queue.to_string(),
  }
}

/// The hovered track of the focused block, with its queue position on the
/// Queue screen.
fn hovered_track(app: &App) -> Option<(TrackInfo, Option<usize>)> {
  let block = app.get_current_route().active_block;
  match block {
    ActiveBlock::TrackTable => app
      .track_table
      .tracks
      .get(app.view.track_table_index)
      .cloned()
      .map(|track| (track, None)),
    ActiveBlock::RecentlyPlayed => app
      .recently_played
      .as_ref()?
      .items
      .get(app.view.recently_played_index)
      .cloned()
      .map(|track| (track, None)),
    ActiveBlock::Queue => {
      let position = app.view.queue_selected_index.checked_sub(1)?;
      app
        .native_queue
        .get(position)
        .cloned()
        .map(|track| (track, Some(position)))
    }
    ActiveBlock::AlbumTracks => match app.album_table_context {
      AlbumTableContext::Full => app
        .selected_album_full
        .as_ref()?
        .album
        .tracks
        .get(app.view.saved_album_tracks_index)
        .cloned(),
      AlbumTableContext::Simplified => {
        let album = app.selected_album_simplified.as_ref()?;
        album.tracks.items.get(album.selected_index).cloned()
      }
    }
    .map(|track| (track, None)),
    ActiveBlock::SearchResultBlock
      if app.view.search_selected_block == SearchResultBlock::SongSearch =>
    {
      let index = app.view.search_selected_tracks_index?;
      app
        .search_results()
        .tracks
        .as_ref()?
        .items
        .get(index)
        .cloned()
        .map(|track| (track, None))
    }
    ActiveBlock::ArtistBlock => {
      let artist = app.artist.as_ref()?;
      if artist.artist_selected_block != ArtistBlock::TopTracks {
        return None;
      }
      artist
        .top_tracks
        .get(artist.selected_top_track_index)
        .cloned()
        .map(|track| (track, None))
    }
    _ => None,
  }
}

/// Open the menu on the hovered row, else on the playing track.
pub fn open_for_hovered(app: &mut App) {
  match hovered_track(app) {
    Some((track, queue_position)) => open(app, track, queue_position),
    None => open_for_playing(app),
  }
}

/// Open the menu on the playing track.
pub fn open_for_playing(app: &mut App) {
  match app.playing_track_info() {
    Some(track) => open(app, track, None),
    None => app.set_status_message(app.strings().status.app.no_current_track, 4),
  }
}

fn open(app: &mut App, track: TrackInfo, queue_position: Option<usize>) {
  if entries(&track, queue_position).is_empty() {
    app.set_status_message(app.strings().status.app.queue_no_uri, 3);
    return;
  }
  app.view.item_menu = Some(ItemMenu {
    track,
    queue_position,
    selected: 0,
  });
}

/// Keys while the menu is open; it takes every key, like the plugin popup.
pub fn handler(key: Key, app: &mut App) {
  let Some(menu) = app.view.item_menu.clone() else {
    return;
  };
  let rows = entries(&menu.track, menu.queue_position);
  let last = rows.len().saturating_sub(1);
  match key {
    Key::Esc => app.view.item_menu = None,
    k if k == app.user_config.keys.back || k == app.user_config.keys.item_actions => {
      app.view.item_menu = None;
    }
    k if common_key_events::down_event(k, &app.user_config.keys) => {
      if let Some(menu) = app.view.item_menu.as_mut() {
        menu.selected = if menu.selected >= last {
          0
        } else {
          menu.selected + 1
        };
      }
    }
    k if common_key_events::up_event(k, &app.user_config.keys) => {
      if let Some(menu) = app.view.item_menu.as_mut() {
        menu.selected = if menu.selected == 0 {
          last
        } else {
          menu.selected - 1
        };
      }
    }
    Key::Enter => {
      app.view.item_menu = None;
      if let Some(entry) = rows.get(menu.selected) {
        run(app, entry, menu.track);
      }
    }
    Key::Char(digit @ '1'..='9') => {
      let index = digit as usize - '1' as usize;
      if let Some(entry) = rows.get(index) {
        app.view.item_menu = None;
        run(app, entry, menu.track);
      }
    }
    _ => {}
  }
}

fn run(app: &mut App, entry: &Entry, track: TrackInfo) {
  let uri = track.uri.clone().unwrap_or_default();
  match entry {
    Entry::Play => {
      app.apply(Action::PlayUris {
        uris: vec![uri],
        offset: None,
      });
    }
    Entry::PlayNext => {
      app.apply(Action::QueueTrackNext(track));
    }
    Entry::Queue => {
      app.apply(Action::QueueTrack(track));
    }
    Entry::AddToPlaylist => {
      app.apply(Action::OpenAddTrackDialogFor {
        track_id: Some(uri),
        track_name: track.name,
      });
    }
    Entry::ToggleLike => {
      app.apply(Action::ToggleSaveTrack(uri));
    }
    Entry::GoToAlbum(id) => {
      app.apply(Action::Open(OpenTarget::Album {
        id: id.clone(),
        from_search: false,
      }));
    }
    Entry::GoToArtist { id, name } => {
      app.apply(Action::Open(OpenTarget::Artist {
        id: id.clone(),
        name: name.clone(),
      }));
    }
    Entry::Radio => {
      app.apply(Action::RecommendFromTrack(track));
    }
    Entry::CopyLink(link) => copy_link(app, link),
    Entry::RemoveFromQueue(position) => {
      app.apply(Action::RemoveFromQueue {
        uri,
        position: *position,
      });
    }
  }
}

fn copy_link(app: &mut App, link: &str) {
  #[cfg(not(target_os = "android"))]
  let copied = app
    .clipboard
    .as_mut()
    .map(|clipboard| clipboard.set_text(link.to_string()).is_ok());
  #[cfg(target_os = "android")]
  let copied: Option<bool> = {
    let _ = link;
    None
  };
  match copied {
    Some(true) => app.set_status_message(app.strings().status.app.link_copied, 2),
    Some(false) => app.set_status_message(app.strings().status.app.clipboard_copy_failed, 4),
    None => app.set_status_message(app.strings().status.app.clipboard_unavailable, 4),
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::core::plugin_api::ArtistRef;

  fn spotify_track() -> TrackInfo {
    let mut track = TrackInfo::from(&crate::core::test_helpers::full_track(
      "4uLU6hMCjMI75M1A2tKUQC",
      "Song",
    ));
    track.album_id = Some("album1".into());
    track.artist_refs = vec![
      ArtistRef {
        id: Some("artist1".into()),
        name: "First".into(),
      },
      ArtistRef {
        id: None,
        name: "Unlinked".into(),
      },
    ];
    track
  }

  #[test]
  fn a_spotify_track_offers_every_action_and_one_row_per_linked_artist() {
    assert_eq!(
      entries(&spotify_track(), Some(2)),
      vec![
        Entry::Play,
        Entry::PlayNext,
        Entry::Queue,
        Entry::AddToPlaylist,
        Entry::ToggleLike,
        Entry::GoToAlbum("album1".into()),
        Entry::GoToArtist {
          id: "artist1".into(),
          name: "First".into()
        },
        Entry::Radio,
        Entry::CopyLink("https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC".into()),
        Entry::RemoveFromQueue(2),
      ]
    );
  }

  #[test]
  fn other_sources_get_only_the_playback_actions() {
    let mut local = spotify_track();
    local.id = None;
    local.uri = Some("file:///music/a.flac".into());
    assert_eq!(
      entries(&local, None),
      vec![Entry::Play, Entry::PlayNext, Entry::Queue]
    );
    local.uri = Some("radio:abc".into());
    assert_eq!(entries(&local, None), vec![Entry::Play]);
    local.uri = None;
    assert!(entries(&local, None).is_empty());
  }

  #[test]
  fn the_menu_opens_on_the_hovered_row_and_walks_with_wrap() {
    let mut app = App::default();
    app.set_track_table(
      vec![spotify_track()],
      crate::core::app::TrackTableContext::SavedTracks,
    );
    app.set_current_route_state(Some(ActiveBlock::TrackTable), Some(ActiveBlock::TrackTable));
    open_for_hovered(&mut app);
    assert_eq!(
      app.view.item_menu.as_ref().map(|menu| menu.selected),
      Some(0)
    );

    handler(Key::Up, &mut app);
    assert_eq!(
      app.view.item_menu.as_ref().map(|menu| menu.selected),
      Some(8)
    );
    handler(Key::Esc, &mut app);
    assert!(app.view.item_menu.is_none());
  }

  #[test]
  fn with_nothing_hovered_or_playing_the_menu_says_so() {
    let mut app = App::default();
    open_for_hovered(&mut app);
    assert!(app.view.item_menu.is_none());
    assert_eq!(
      app.status_message(),
      Some(app.strings().status.app.no_current_track)
    );
  }
}
