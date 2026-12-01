extern crate unicode_width;

use crate::core::action::{Action, OpenTarget};
use crate::core::app::{ActiveBlock, App, InputContext, RouteId};
use crate::tui::event::Key;
use rspotify::prelude::Id;
use std::convert::TryInto;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

// Handle event when the search input block is active
pub fn handler(key: Key, app: &mut App) {
  let before = app.view.input.clone();
  edit(key, app);
  if app.view.input_context == InputContext::FindInList && app.view.input != before {
    find_live(app);
  }
}

fn edit(key: Key, app: &mut App) {
  match key {
    Key::Ctrl('k') => {
      app
        .view
        .input
        .drain(app.view.input_idx..app.view.input.len());
    }
    Key::Ctrl('u') => {
      app.view.input.drain(..app.view.input_idx);
      app.view.input_idx = 0;
      app.view.input_cursor_position = 0;
    }
    Key::Ctrl('l') => {
      app.view.input = vec![];
      app.view.input_idx = 0;
      app.view.input_cursor_position = 0;
    }
    Key::Ctrl('w') => {
      if app.view.input_cursor_position == 0 {
        return;
      }
      let word_end = match app.view.input[..app.view.input_idx]
        .iter()
        .rposition(|&x| x != ' ')
      {
        Some(index) => index + 1,
        None => 0,
      };
      let word_start = match app.view.input[..word_end].iter().rposition(|&x| x == ' ') {
        Some(index) => index + 1,
        None => 0,
      };
      let deleted: String = app.view.input[word_start..app.view.input_idx]
        .iter()
        .collect();
      let deleted_len: u16 = UnicodeWidthStr::width(deleted.as_str()).try_into().unwrap();
      app.view.input.drain(word_start..app.view.input_idx);
      app.view.input_idx = word_start;
      app.view.input_cursor_position -= deleted_len;
    }
    Key::End | Key::Ctrl('e') => {
      app.view.input_idx = app.view.input.len();
      let input_string: String = app.view.input.iter().collect();
      app.view.input_cursor_position = UnicodeWidthStr::width(input_string.as_str())
        .try_into()
        .unwrap();
    }
    Key::Home | Key::Ctrl('a') => {
      app.view.input_idx = 0;
      app.view.input_cursor_position = 0;
    }
    Key::Left | Key::Ctrl('b') if !app.view.input.is_empty() && app.view.input_idx > 0 => {
      let last_c = app.view.input[app.view.input_idx - 1];
      app.view.input_idx -= 1;
      app.view.input_cursor_position -= compute_character_width(last_c);
    }
    Key::Right | Key::Ctrl('f') if app.view.input_idx < app.view.input.len() => {
      let next_c = app.view.input[app.view.input_idx];
      app.view.input_idx += 1;
      app.view.input_cursor_position += compute_character_width(next_c);
    }
    Key::Tab if app.view.input_context == InputContext::Command => {
      let line: String = app.view.input.iter().collect();
      let completed = crate::core::command::complete_command(&line, &app.device_names());
      set_input(app, &completed);
    }
    Key::Down | Key::Ctrl('n') if app.view.input_context == InputContext::FindInList => {
      find_step(app, super::find::Direction::Forward);
    }
    Key::Up | Key::Ctrl('p') if app.view.input_context == InputContext::FindInList => {
      find_step(app, super::find::Direction::Backward);
    }
    Key::Esc => match app.view.input_context {
      InputContext::Command => leave_command_line(app),
      InputContext::FindInList => {
        let origin = app.view.find_origin;
        if let Some((block, _)) = app.view.input_return {
          super::find::set_cursor(app, block, origin);
        }
        leave_command_line(app);
      }
      InputContext::PlaylistTrackSearch | InputContext::SavedTrackSearch => {
        app.view.input_context = InputContext::GlobalSearch;
        app.set_current_route_state(Some(ActiveBlock::TrackTable), Some(ActiveBlock::TrackTable));
      }
      InputContext::GlobalSearch => {
        app.set_current_route_state(Some(ActiveBlock::Empty), Some(ActiveBlock::Library));
      }
    },
    Key::Enter => {
      let input_str: String = app.view.input.iter().collect();

      process_input(app, input_str);
    }
    Key::Char(c) => {
      app.view.input.insert(app.view.input_idx, c);
      app.view.input_idx += 1;
      app.view.input_cursor_position += compute_character_width(c);
    }
    Key::Backspace | Key::Ctrl('h') if !app.view.input.is_empty() && app.view.input_idx > 0 => {
      let last_c = app.view.input.remove(app.view.input_idx - 1);
      app.view.input_idx -= 1;
      app.view.input_cursor_position -= compute_character_width(last_c);
    }
    Key::Delete | Key::Ctrl('d')
      if !app.view.input.is_empty() && app.view.input_idx < app.view.input.len() =>
    {
      app.view.input.remove(app.view.input_idx);
    }
    _ => {}
  }
}

fn process_input(app: &mut App, input: String) {
  if app.view.input_context == InputContext::FindInList {
    if !app.view.find_jumped {
      find_step(app, super::find::Direction::Forward);
    }
    app.view.find_query = input.trim().to_string();
    leave_command_line(app);
    return;
  }
  if app.view.input_context == InputContext::Command {
    process_command(app, &input);
    return;
  }
  if app.view.input_context == InputContext::PlaylistTrackSearch {
    process_playlist_track_search(app, input);
    return;
  }
  if app.view.input_context == InputContext::SavedTrackSearch {
    process_saved_track_search(app, input);
    return;
  }

  // Don't do anything if there is no input
  if input.is_empty() {
    return;
  }

  // On searching for a track, clear the playlist selection
  app.view.selected_playlist_index = Some(0);

  if attempt_process_uri(app, &input, "https://open.spotify.com/", "/")
    || attempt_process_uri(app, &input, "spotify:", ":")
  {
    return;
  }

  // Default fallback behavior: treat the input as a raw search phrase, routed
  // to the active source's catalog.
  app.apply(Action::SearchActiveSource(input));
  app.push_navigation_stack(RouteId::Search, ActiveBlock::SearchResultBlock);
  // push_navigation_stack is a no-op when the Search route is already on top, which
  // otherwise leaves focus trapped in the input box. Force focus onto the results so
  // submitting a search always escapes the search box (#191).
  app.set_current_route_state(
    Some(ActiveBlock::SearchResultBlock),
    Some(ActiveBlock::SearchResultBlock),
  );
}

/// Replace the input line and put the cursor at its end.
fn set_input(app: &mut App, text: &str) {
  app.view.input = text.chars().collect();
  app.view.input_idx = app.view.input.len();
  app.view.input_cursor_position = UnicodeWidthStr::width(text).try_into().unwrap_or(u16::MAX);
}

/// Leave the command line for the block it was opened from.
fn leave_command_line(app: &mut App) {
  app.view.input_context = InputContext::GlobalSearch;
  app.view.input.clear();
  app.view.input_idx = 0;
  app.view.input_cursor_position = 0;
  let (active, hovered) = app
    .view
    .input_return
    .take()
    .unwrap_or((ActiveBlock::Empty, ActiveBlock::Library));
  app.set_current_route_state(Some(active), Some(hovered));
}

fn process_command(app: &mut App, input: &str) {
  use crate::core::app::CommandOutcome;
  leave_command_line(app);
  match app.run_command(input) {
    CommandOutcome::Done => {}
    CommandOutcome::Search(text) => {
      if super::open_global_search(app) {
        process_input(app, text);
      }
    }
    CommandOutcome::Help => super::help_menu::open(app),
    CommandOutcome::Quit => app.push_navigation_stack(RouteId::ExitPrompt, ActiveBlock::ExitPrompt),
  }
}

/// The block find walks: the one the prompt was opened over.
fn find_block(app: &App) -> Option<ActiveBlock> {
  app.view.input_return.map(|(block, _)| block)
}

/// Re-run the query from the row find opened on, as the user types.
fn find_live(app: &mut App) {
  let Some(block) = find_block(app) else {
    return;
  };
  let query: String = app.view.input.iter().collect();
  let origin = app.view.find_origin;
  super::find::set_cursor(app, block, origin);
  let from = super::find::current_row(app, block);
  if super::find::jump(app, block, &query, from, super::find::Direction::Forward) {
    app.view.find_jumped = true;
  } else if !query.trim().is_empty() {
    app.set_status_message(app.strings().status.app.find_no_match(query.trim()), 2);
  }
}

/// Walk to the next or previous match after the cursor.
fn find_step(app: &mut App, direction: super::find::Direction) {
  let Some(block) = find_block(app) else {
    return;
  };
  let query: String = app.view.input.iter().collect();
  let row = super::find::current_row(app, block);
  let from = match direction {
    super::find::Direction::Forward => row + 1,
    super::find::Direction::Backward => row.checked_sub(1).unwrap_or(usize::MAX),
  };
  if super::find::jump(app, block, &query, from, direction) {
    app.view.find_jumped = true;
  } else if !query.trim().is_empty() {
    app.set_status_message(app.strings().status.app.find_no_match(query.trim()), 2);
  }
}

/// Open find over the current list, offering the last query again.
pub(super) fn open_find(app: &mut App) {
  let route = app.get_current_route();
  let block = route.active_block;
  if !super::find::supports(app, block) {
    app.set_status_message(app.strings().status.app.find_unsupported, 3);
    return;
  }
  app.view.input_return = Some((block, route.hovered_block));
  app.view.find_origin = super::find::raw_cursor(app, block);
  app.view.find_jumped = false;
  app.view.input_context = InputContext::FindInList;
  let query = app.view.find_query.clone();
  set_input(app, &query);
  app.set_current_route_state(Some(ActiveBlock::Input), Some(ActiveBlock::Input));
}

/// Open the `:` command line over the current block; Esc or Enter returns there.
pub(super) fn open_command_line(app: &mut App) {
  open_command_line_with(app, "");
}

/// The command line with `text` already typed, the cursor at its end.
pub(super) fn open_command_line_with(app: &mut App, text: &str) {
  if app.get_current_route().id == RouteId::Error {
    app.clear_api_error();
  }
  let route = app.get_current_route();
  app.view.input_return = Some((route.active_block, route.hovered_block));
  app.view.input_context = InputContext::Command;
  set_input(app, text);
  app.set_current_route_state(Some(ActiveBlock::Input), Some(ActiveBlock::Input));
}

fn process_playlist_track_search(app: &mut App, input: String) {
  let query = input.trim().to_string();
  app.view.input_context = InputContext::GlobalSearch;
  app.set_current_route_state(Some(ActiveBlock::TrackTable), Some(ActiveBlock::TrackTable));

  if query.is_empty() {
    app.clear_playlist_track_filter();
    return;
  }

  if let Some(playlist_id) = app.current_playlist_track_table_id() {
    if app.try_search_playlist_tracks_from_cached_pages(&playlist_id, &query) {
      return;
    }

    // Otherwise, dispatch background task
    app.apply(Action::SearchPlaylistTracks {
      playlist_id: playlist_id.id().to_string(),
      query,
    });
  }
}

fn process_saved_track_search(app: &mut App, input: String) {
  let query = input.trim().to_string();
  app.view.input_context = InputContext::GlobalSearch;
  app.set_current_route_state(Some(ActiveBlock::TrackTable), Some(ActiveBlock::TrackTable));

  if query.is_empty() {
    app.clear_saved_track_filter();
    return;
  }

  // A miss leaves the table alone: the cache cannot answer yet.
  if !app.try_search_saved_tracks_from_cached_pages(&query) {
    app.set_status_message(app.strings().status.app.liked_loading, 3);
  }
}

fn spotify_resource_id(base: &str, uri: &str, sep: &str, resource_type: &str) -> (String, bool) {
  let uri_prefix = format!("{}{}{}", base, resource_type, sep);
  let id_string_with_query_params = uri.trim_start_matches(&uri_prefix);
  let query_idx = id_string_with_query_params
    .find('?')
    .unwrap_or(id_string_with_query_params.len());
  let id_string = id_string_with_query_params[0..query_idx].to_string();
  // If the lengths aren't equal, we must have found a match.
  let matched = id_string_with_query_params.len() != uri.len() && id_string.len() != uri.len();
  (id_string, matched)
}

// Returns true if the input was successfully processed as a Spotify URI.
fn attempt_process_uri(app: &mut App, input: &str, base: &str, sep: &str) -> bool {
  let (album_id, matched) = spotify_resource_id(base, input, sep, "album");
  if matched {
    app.apply(Action::Open(OpenTarget::Album {
      id: album_id,
      from_search: false,
    }));
    return true;
  }

  let (artist_id, matched) = spotify_resource_id(base, input, sep, "artist");
  if matched {
    app.apply(Action::Open(OpenTarget::Artist {
      id: artist_id,
      name: String::new(),
    }));
    return true;
  }

  let (track_id, matched) = spotify_resource_id(base, input, sep, "track");
  if matched {
    app.apply(Action::Open(OpenTarget::TrackAlbum(track_id)));
    return true;
  }

  let (playlist_id, matched) = spotify_resource_id(base, input, sep, "playlist");
  if matched {
    app.apply(Action::Open(OpenTarget::Playlist {
      id: playlist_id,
      from_search: false,
    }));
    return true;
  }

  let (show_id, matched) = spotify_resource_id(base, input, sep, "show");
  if matched {
    app.apply(Action::Open(OpenTarget::Show(show_id)));
    return true;
  }

  false
}

fn compute_character_width(character: char) -> u16 {
  UnicodeWidthChar::width(character)
    .unwrap()
    .try_into()
    .unwrap()
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::core::pagination::Paged;
  use crate::core::plugin_api::TrackInfo;
  use crate::core::test_helpers::full_track;
  use crate::core::user_config::UserConfig;
  use crate::infra::network::IoEvent;
  use rspotify::model::idtypes::PlaylistId;
  use rspotify::prelude::Id;

  fn str_to_vec_char(s: &str) -> Vec<char> {
    String::from(s).chars().collect()
  }

  #[test]
  fn test_compute_character_width_with_multiple_characters() {
    assert_eq!(1, compute_character_width('a'));
    assert_eq!(1, compute_character_width('ß'));
    assert_eq!(1, compute_character_width('ç'));
  }

  #[test]
  fn test_input_handler_clear_input_on_ctrl_l() {
    let mut app = App::default();

    app.view.input = str_to_vec_char("My text");

    handler(Key::Ctrl('l'), &mut app);

    assert_eq!(app.view.input, str_to_vec_char(""));
  }

  #[test]
  fn test_input_handler_ctrl_u() {
    let mut app = App::default();

    app.view.input = str_to_vec_char("My text");

    handler(Key::Ctrl('u'), &mut app);
    assert_eq!(app.view.input, str_to_vec_char("My text"));

    app.view.input_cursor_position = 3;
    app.view.input_idx = 3;
    handler(Key::Ctrl('u'), &mut app);
    assert_eq!(app.view.input, str_to_vec_char("text"));
  }

  #[test]
  fn test_input_handler_ctrl_k() {
    let mut app = App::default();

    app.view.input = str_to_vec_char("My text");

    handler(Key::Ctrl('k'), &mut app);
    assert_eq!(app.view.input, str_to_vec_char(""));

    app.view.input = str_to_vec_char("My text");
    app.view.input_cursor_position = 2;
    app.view.input_idx = 2;
    handler(Key::Ctrl('k'), &mut app);
    assert_eq!(app.view.input, str_to_vec_char("My"));

    handler(Key::Ctrl('k'), &mut app);
    assert_eq!(app.view.input, str_to_vec_char("My"));
  }

  #[test]
  fn test_input_handler_ctrl_w() {
    let mut app = App::default();

    app.view.input = str_to_vec_char("My text");

    handler(Key::Ctrl('w'), &mut app);
    assert_eq!(app.view.input, str_to_vec_char("My text"));

    app.view.input_cursor_position = 3;
    app.view.input_idx = 3;
    handler(Key::Ctrl('w'), &mut app);
    assert_eq!(app.view.input, str_to_vec_char("text"));
    assert_eq!(app.view.input_cursor_position, 0);
    assert_eq!(app.view.input_idx, 0);

    app.view.input = str_to_vec_char("    ");
    app.view.input_cursor_position = 3;
    app.view.input_idx = 3;
    handler(Key::Ctrl('w'), &mut app);
    assert_eq!(app.view.input, str_to_vec_char(" "));
    assert_eq!(app.view.input_cursor_position, 0);
    assert_eq!(app.view.input_idx, 0);
    app.view.input_cursor_position = 1;
    app.view.input_idx = 1;
    handler(Key::Ctrl('w'), &mut app);
    assert_eq!(app.view.input, str_to_vec_char(""));
    assert_eq!(app.view.input_cursor_position, 0);
    assert_eq!(app.view.input_idx, 0);

    app.view.input = str_to_vec_char("Hello there  ");
    app.view.input_cursor_position = 13;
    app.view.input_idx = 13;
    handler(Key::Ctrl('w'), &mut app);
    assert_eq!(app.view.input, str_to_vec_char("Hello "));
    assert_eq!(app.view.input_cursor_position, 6);
    assert_eq!(app.view.input_idx, 6);
  }

  #[test]
  fn test_input_handler_esc_back_to_playlist() {
    let mut app = App::default();

    app.set_current_route_state(Some(ActiveBlock::MyPlaylists), None);
    handler(Key::Esc, &mut app);

    let current_route = app.get_current_route();
    assert_eq!(current_route.active_block, ActiveBlock::Empty);
  }

  #[test]
  fn playlist_search_esc_returns_focus_to_track_table() {
    let mut app = App::default();
    app.view.input_context = InputContext::PlaylistTrackSearch;

    handler(Key::Esc, &mut app);

    let current_route = app.get_current_route();
    assert_eq!(current_route.active_block, ActiveBlock::TrackTable);
    assert_eq!(current_route.hovered_block, ActiveBlock::TrackTable);
    assert_eq!(app.view.input_context, InputContext::GlobalSearch);
  }

  #[test]
  fn playlist_search_enter_dispatches_playlist_search() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut app = App::new(
      tx,
      crate::core::user_config::UserConfig::new(),
      Some(std::time::SystemTime::now()),
    );
    let playlist_id = PlaylistId::from_id("37i9dQZF1DX4WYpdgoIcn6")
      .unwrap()
      .into_static();

    app.track_table.context = Some(crate::core::app::TrackTableContext::MyPlaylists);
    app.playlist_track_table_id = Some(playlist_id.clone());
    app.view.input_context = InputContext::PlaylistTrackSearch;
    app.view.input = str_to_vec_char("queen rock");
    app.view.input_idx = app.view.input.len();
    app.view.input_cursor_position = app.view.input.len() as u16;

    handler(Key::Enter, &mut app);

    match rx.recv().unwrap() {
      IoEvent::SearchPlaylistTracks(id, query) => {
        assert_eq!(id, playlist_id.id());
        assert_eq!(query, "queen rock");
      }
      _ => panic!("unexpected event"),
    }
    assert_eq!(app.view.input_context, InputContext::GlobalSearch);
    assert_eq!(
      app.get_current_route().active_block,
      ActiveBlock::TrackTable
    );
    assert_eq!(
      app.pending_playlist_track_search,
      Some("queen rock".to_string())
    );
    assert_eq!(
      app.status_message(),
      Some("Searching playlist for \"queen rock\"…")
    );
  }

  #[test]
  fn empty_playlist_search_clears_filter_without_dispatching() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut app = App::new(
      tx,
      crate::core::user_config::UserConfig::new(),
      Some(std::time::SystemTime::now()),
    );
    let playlist_id = PlaylistId::from_id("37i9dQZF1DX4WYpdgoIcn6")
      .unwrap()
      .into_static();

    app.track_table.context = Some(crate::core::app::TrackTableContext::MyPlaylists);
    app.playlist_track_table_id = Some(playlist_id);
    app.view.input_context = InputContext::PlaylistTrackSearch;
    app.active_playlist_track_filter = Some("old".to_string());

    handler(Key::Enter, &mut app);

    assert!(app.active_playlist_track_filter.is_none());
    assert!(rx.try_recv().is_err());
  }

  /// A Liked Songs table over a one-page cache whose ids are all liked, which
  /// is what the saved-track search reads.
  fn app_with_liked_songs_cache(ids: &[&str]) -> (App, std::sync::mpsc::Receiver<IoEvent>) {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut app = App::new(tx, UserConfig::new(), Some(std::time::SystemTime::now()));
    let items = ids
      .iter()
      .enumerate()
      .map(|(index, id)| TrackInfo::from(&full_track(id, &format!("Track {index}"))))
      .collect();
    app.library_mut().saved_tracks.upsert_page_by_offset(Paged {
      items,
      limit: ids.len() as u32,
      next: None,
      offset: 0,
      previous: None,
      total: ids.len() as u32,
    });
    for id in ids {
      app.liked_song_ids_set_mut().insert(id.to_string());
    }
    // Loading the continuous table is what names the context SavedTracks.
    app.set_saved_tracks_to_table_continuous();
    (app, rx)
  }

  #[test]
  fn saved_track_search_esc_returns_focus_to_track_table() {
    let mut app = App::default();
    app.view.input_context = InputContext::SavedTrackSearch;

    handler(Key::Esc, &mut app);

    let current_route = app.get_current_route();
    assert_eq!(current_route.active_block, ActiveBlock::TrackTable);
    assert_eq!(current_route.hovered_block, ActiveBlock::TrackTable);
    assert_eq!(app.view.input_context, InputContext::GlobalSearch);
  }

  #[test]
  fn saved_track_search_enter_filters_the_cached_liked_rows() {
    let (mut app, rx) = app_with_liked_songs_cache(&[
      "0000000000000000000001",
      "0000000000000000000002",
      "0000000000000000000003",
    ]);
    app.view.input_context = InputContext::SavedTrackSearch;
    app.view.input = str_to_vec_char("Track 1");
    app.view.input_idx = app.view.input.len();
    app.view.input_cursor_position = app.view.input.len() as u16;

    handler(Key::Enter, &mut app);

    assert!(app.is_saved_track_filter_active());
    assert_eq!(
      app
        .track_table
        .tracks
        .iter()
        .map(|track| track.name.as_str())
        .collect::<Vec<_>>(),
      vec!["Track 1"]
    );
    assert_eq!(app.view.input_context, InputContext::GlobalSearch);
    assert_eq!(
      app.get_current_route().active_block,
      ActiveBlock::TrackTable
    );
    assert!(
      rx.try_recv().is_err(),
      "the cached pages answer the search; nothing is dispatched"
    );
  }

  #[test]
  fn empty_saved_track_search_clears_the_filter_without_dispatching() {
    let (mut app, rx) = app_with_liked_songs_cache(&[
      "0000000000000000000001",
      "0000000000000000000002",
      "0000000000000000000003",
    ]);
    app.view.input_context = InputContext::SavedTrackSearch;
    assert!(app.try_search_saved_tracks_from_cached_pages("Track 1"));

    handler(Key::Enter, &mut app);

    assert!(!app.is_saved_track_filter_active());
    assert_eq!(app.track_table.tracks.len(), 3, "the cached rows come back");
    assert!(rx.try_recv().is_err());
  }

  #[test]
  fn saved_track_search_without_a_complete_cache_leaves_the_table_alone() {
    let (mut app, rx) = app_with_liked_songs_cache(&["0000000000000000000001"]);
    // The table still has a page to fetch, so the cache cannot answer yet.
    app.saved_tracks_mut().pages[0].next = Some("next".to_string());
    app.view.input_context = InputContext::SavedTrackSearch;
    app.view.input = str_to_vec_char("Track 0");
    app.view.input_idx = app.view.input.len();
    app.view.input_cursor_position = app.view.input.len() as u16;

    handler(Key::Enter, &mut app);

    assert!(!app.is_saved_track_filter_active());
    assert_eq!(app.track_table.tracks.len(), 1);
    assert!(rx.try_recv().is_err());
  }

  #[test]
  fn search_enter_on_search_route_moves_focus_to_results() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut app = App::new(
      tx,
      crate::core::user_config::UserConfig::new(),
      Some(std::time::SystemTime::now()),
    );

    // Already on the Search route with focus in the input box. This is the case
    // that previously left focus trapped in the search box on submit (#191).
    app.push_navigation_stack(RouteId::Search, ActiveBlock::Input);
    app.view.input = str_to_vec_char("daft punk");
    app.view.input_idx = app.view.input.len();
    app.view.input_cursor_position = app.view.input.len() as u16;

    handler(Key::Enter, &mut app);

    match rx.recv().unwrap() {
      IoEvent::GetSearchResults(query, _) => assert_eq!(query, "daft punk"),
      _ => panic!("unexpected event"),
    }

    let route = app.get_current_route();
    assert_eq!(route.active_block, ActiveBlock::SearchResultBlock);
    assert_eq!(route.hovered_block, ActiveBlock::SearchResultBlock);
  }

  #[test]
  fn test_input_handler_on_enter_text() {
    let mut app = App::default();

    app.view.input = str_to_vec_char("My tex");
    app.view.input_cursor_position = app.view.input.len().try_into().unwrap();
    app.view.input_idx = app.view.input.len();

    handler(Key::Char('t'), &mut app);

    assert_eq!(app.view.input, str_to_vec_char("My text"));
  }

  #[test]
  fn test_input_handler_backspace() {
    let mut app = App::default();

    app.view.input = str_to_vec_char("My text");
    app.view.input_cursor_position = app.view.input.len().try_into().unwrap();
    app.view.input_idx = app.view.input.len();

    handler(Key::Backspace, &mut app);
    assert_eq!(app.view.input, str_to_vec_char("My tex"));

    // Test that backspace deletes from the cursor position
    app.view.input_idx = 2;
    app.view.input_cursor_position = 2;

    handler(Key::Backspace, &mut app);
    assert_eq!(app.view.input, str_to_vec_char("M tex"));

    app.view.input_idx = 1;
    app.view.input_cursor_position = 1;

    handler(Key::Ctrl('h'), &mut app);
    assert_eq!(app.view.input, str_to_vec_char(" tex"));
  }

  #[test]
  fn test_input_handler_delete() {
    let mut app = App::default();

    app.view.input = str_to_vec_char("My text");
    app.view.input_idx = 3;
    app.view.input_cursor_position = 3;

    handler(Key::Delete, &mut app);
    assert_eq!(app.view.input, str_to_vec_char("My ext"));

    app.view.input = str_to_vec_char("ラスト");
    app.view.input_idx = 1;
    app.view.input_cursor_position = 1;

    handler(Key::Delete, &mut app);
    assert_eq!(app.view.input, str_to_vec_char("ラト"));

    app.view.input = str_to_vec_char("Rust");
    app.view.input_idx = 2;
    app.view.input_cursor_position = 2;

    handler(Key::Ctrl('d'), &mut app);
    assert_eq!(app.view.input, str_to_vec_char("Rut"));
  }

  #[test]
  fn test_input_handler_left_event() {
    let mut app = App::default();

    app.view.input = str_to_vec_char("My text");
    let input_len = app.view.input.len().try_into().unwrap();
    app.view.input_idx = app.view.input.len();
    app.view.input_cursor_position = input_len;

    handler(Key::Left, &mut app);
    assert_eq!(app.view.input_cursor_position, input_len - 1);
    handler(Key::Left, &mut app);
    assert_eq!(app.view.input_cursor_position, input_len - 2);
    handler(Key::Left, &mut app);
    assert_eq!(app.view.input_cursor_position, input_len - 3);
    handler(Key::Ctrl('b'), &mut app);
    assert_eq!(app.view.input_cursor_position, input_len - 4);
    handler(Key::Ctrl('b'), &mut app);
    assert_eq!(app.view.input_cursor_position, input_len - 5);

    // Pretend to smash the left event to test the we have no out-of-bounds crash
    for _ in 0..20 {
      handler(Key::Left, &mut app);
    }

    assert_eq!(app.view.input_cursor_position, 0);
  }

  #[test]
  fn test_input_handler_on_enter_text_non_english_char() {
    let mut app = App::default();

    app.view.input = str_to_vec_char("ыа");
    app.view.input_cursor_position = app.view.input.len().try_into().unwrap();
    app.view.input_idx = app.view.input.len();

    handler(Key::Char('ы'), &mut app);

    assert_eq!(app.view.input, str_to_vec_char("ыаы"));
  }

  #[test]
  fn test_input_handler_on_enter_text_wide_char() {
    let mut app = App::default();

    app.view.input = str_to_vec_char("你");
    app.view.input_cursor_position = 2; // 你 is 2 char wide
    app.view.input_idx = 1; // 1 char

    handler(Key::Char('好'), &mut app);

    assert_eq!(app.view.input, str_to_vec_char("你好"));
    assert_eq!(app.view.input_idx, 2);
    assert_eq!(app.view.input_cursor_position, 4);
  }

  mod test_uri_parsing {
    use super::*;

    const URI_BASE: &str = "spotify:";
    const URL_BASE: &str = "https://open.spotify.com/";

    fn check_uri_parse(expected_id: &str, parsed: (String, bool)) {
      assert!(parsed.1);
      assert_eq!(parsed.0, expected_id);
    }

    fn run_test_for_id_and_resource_type(id: &str, resource_type: &str) {
      check_uri_parse(
        id,
        spotify_resource_id(
          URI_BASE,
          &format!("spotify:{}:{}", resource_type, id),
          ":",
          resource_type,
        ),
      );
      check_uri_parse(
        id,
        spotify_resource_id(
          URL_BASE,
          &format!("https://open.spotify.com/{}/{}", resource_type, id),
          "/",
          resource_type,
        ),
      )
    }

    #[test]
    fn artist() {
      let expected_artist_id = "2ye2Wgw4gimLv2eAKyk1NB";
      run_test_for_id_and_resource_type(expected_artist_id, "artist");
    }

    #[test]
    fn album() {
      let expected_album_id = "5gzLOflH95LkKYE6XSXE9k";
      run_test_for_id_and_resource_type(expected_album_id, "album");
    }

    #[test]
    fn playlist() {
      let expected_playlist_id = "1cJ6lPBYj2fscs0kqBHsVV";
      run_test_for_id_and_resource_type(expected_playlist_id, "playlist");
    }

    #[test]
    fn show() {
      let expected_show_id = "3aNsrV6lkzmcU1w8u8kA7N";
      run_test_for_id_and_resource_type(expected_show_id, "show");
    }

    #[test]
    fn track() {
      let expected_track_id = "10igKaIKsSB6ZnWxPxPvKO";
      run_test_for_id_and_resource_type(expected_track_id, "track");
    }

    #[test]
    fn invalid_format_doesnt_match() {
      let swapped = "show:spotify:3aNsrV6lkzmcU1w8u8kA7N";
      let totally_wrong = "hehe-haha-3aNsrV6lkzmcU1w8u8kA7N";
      let random = "random string";
      let (_, matched) = spotify_resource_id(URI_BASE, swapped, ":", "track");
      assert!(!matched);
      let (_, matched) = spotify_resource_id(URI_BASE, totally_wrong, ":", "track");
      assert!(!matched);
      let (_, matched) = spotify_resource_id(URL_BASE, totally_wrong, "/", "track");
      assert!(!matched);
      let (_, matched) = spotify_resource_id(URL_BASE, random, "/", "track");
      assert!(!matched);
    }

    #[test]
    fn parse_with_query_parameters() {
      // If this test ever fails due to some change to the parsing logic, it is likely a sign we
      // should just integrate the url crate instead of trying to do things ourselves.
      let playlist_url_with_query =
        "https://open.spotify.com/playlist/1cJ6lPBYj2fscs0kqBHsVV?si=OdwuJsbsSeuUAOadehng3A";
      let playlist_url = "https://open.spotify.com/playlist/1cJ6lPBYj2fscs0kqBHsVV";
      let expected_id = "1cJ6lPBYj2fscs0kqBHsVV";

      let (actual_id, matched) = spotify_resource_id(URL_BASE, playlist_url, "/", "playlist");
      assert!(matched);
      assert_eq!(actual_id, expected_id);

      let (actual_id, matched) =
        spotify_resource_id(URL_BASE, playlist_url_with_query, "/", "playlist");
      assert!(matched);
      assert_eq!(actual_id, expected_id);
    }

    #[test]
    fn mismatched_resource_types_do_not_match() {
      let playlist_url =
        "https://open.spotify.com/playlist/1cJ6lPBYj2fscs0kqBHsVV?si=OdwuJsbsSeuUAOadehng3A";
      let (_, matched) = spotify_resource_id(URL_BASE, playlist_url, "/", "album");
      assert!(!matched);
    }
  }

  fn type_line(app: &mut App, text: &str) {
    for c in text.chars() {
      handler(Key::Char(c), app);
    }
  }

  #[test]
  fn the_command_line_runs_a_command_and_returns_to_the_block_it_left() {
    let mut app = App::default();
    app.set_current_route_state(Some(ActiveBlock::TrackTable), Some(ActiveBlock::TrackTable));
    open_command_line(&mut app);
    assert_eq!(app.view.input_context, InputContext::Command);

    type_line(&mut app, "sleep 20");
    handler(Key::Enter, &mut app);

    assert!(app.sleep_timer_remaining().is_some());
    assert_eq!(app.view.input_context, InputContext::GlobalSearch);
    assert!(app.view.input.is_empty());
    assert_eq!(
      app.get_current_route().active_block,
      ActiveBlock::TrackTable
    );
  }

  #[test]
  fn tab_completes_and_esc_leaves_the_command_line_untouched() {
    let mut app = App::default();
    app.set_current_route_state(Some(ActiveBlock::Empty), Some(ActiveBlock::Library));
    open_command_line(&mut app);
    type_line(&mut app, "sl");
    handler(Key::Tab, &mut app);
    assert_eq!(app.view.input.iter().collect::<String>(), "sleep ");
    assert_eq!(app.view.input_idx, 6);

    handler(Key::Esc, &mut app);

    assert!(app.sleep_timer_remaining().is_none());
    assert_eq!(app.get_current_route().hovered_block, ActiveBlock::Library);
  }

  fn named(name: &str) -> TrackInfo {
    let mut track = TrackInfo::from(&full_track("0", name));
    track.name = name.into();
    track
  }

  #[test]
  fn find_moves_the_cursor_as_you_type_and_esc_puts_it_back() {
    let mut app = App::default();
    app.set_track_table(
      vec![
        named("Alpha"),
        named("Beta"),
        named("Gamma"),
        named("Beta Two"),
      ],
      crate::core::app::TrackTableContext::SavedTracks,
    );
    app.set_current_route_state(Some(ActiveBlock::TrackTable), Some(ActiveBlock::TrackTable));
    open_find(&mut app);
    type_line(&mut app, "bet");
    assert_eq!(app.view.track_table_index, 1);
    handler(Key::Down, &mut app);
    assert_eq!(app.view.track_table_index, 3);
    handler(Key::Down, &mut app);
    assert_eq!(app.view.track_table_index, 1, "the walk wraps");

    handler(Key::Esc, &mut app);

    assert_eq!(app.view.track_table_index, 0);
    assert_eq!(
      app.get_current_route().active_block,
      ActiveBlock::TrackTable
    );
  }

  #[test]
  fn enter_keeps_the_match_and_reopening_offers_the_query_for_the_next_one() {
    let mut app = App::default();
    app.set_track_table(
      vec![named("Alpha"), named("Beta"), named("Beta Two")],
      crate::core::app::TrackTableContext::SavedTracks,
    );
    app.set_current_route_state(Some(ActiveBlock::TrackTable), Some(ActiveBlock::TrackTable));
    open_find(&mut app);
    type_line(&mut app, "beta");
    handler(Key::Enter, &mut app);
    assert_eq!(app.view.track_table_index, 1);

    open_find(&mut app);
    handler(Key::Enter, &mut app);

    assert_eq!(app.view.track_table_index, 2);
  }
}
