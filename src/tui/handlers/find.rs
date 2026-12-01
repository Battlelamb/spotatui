//! Find in the open list: the cursor jumps to rows whose title, artists or
//! album contain every typed word. Presentation only: it moves `view` cursors.

use crate::core::app::{ActiveBlock, AlbumTableContext, App};
use crate::core::plugin_api::TrackInfo;

/// Which way a repeated find walks.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Direction {
  Forward,
  Backward,
}

/// The rows of the list a block shows, with the cursor index of the first row.
fn rows(app: &App, block: ActiveBlock) -> Option<(Vec<&TrackInfo>, usize)> {
  match block {
    ActiveBlock::TrackTable => Some((app.track_table.tracks.iter().collect(), 0)),
    ActiveBlock::RecentlyPlayed => Some((app.recently_played.as_ref()?.items.iter().collect(), 0)),
    // Row 0 of the Queue screen is the now-playing header.
    ActiveBlock::Queue => Some((app.native_queue.iter().collect(), 1)),
    ActiveBlock::AlbumTracks if app.album_table_context == AlbumTableContext::Full => Some((
      app
        .selected_album_full
        .as_ref()?
        .album
        .tracks
        .iter()
        .collect(),
      0,
    )),
    _ => None,
  }
}

fn cursor(app: &mut App, block: ActiveBlock) -> Option<&mut usize> {
  match block {
    ActiveBlock::TrackTable => Some(&mut app.view.track_table_index),
    ActiveBlock::RecentlyPlayed => Some(&mut app.view.recently_played_index),
    ActiveBlock::Queue => Some(&mut app.view.queue_selected_index),
    ActiveBlock::AlbumTracks => Some(&mut app.view.saved_album_tracks_index),
    _ => None,
  }
}

/// Whether a block has a list find can walk.
pub fn supports(app: &App, block: ActiveBlock) -> bool {
  rows(app, block).is_some()
}

/// Every word of `query` (case-insensitive) occurs in the title, an artist or the album.
fn matches(track: &TrackInfo, words: &[String]) -> bool {
  let haystack =
    format!("{} {} {}", track.name, track.artists.join(" "), track.album).to_lowercase();
  words.iter().all(|word| haystack.contains(word.as_str()))
}

/// The next matching index from `start` (inclusive) in `direction`, wrapping.
pub fn next_match(
  rows: &[&TrackInfo],
  query: &str,
  start: usize,
  direction: Direction,
) -> Option<usize> {
  let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
  if words.is_empty() || rows.is_empty() {
    return None;
  }
  let len = rows.len();
  // Past either end wraps to the side the walk continues from.
  let start = if start < len {
    start
  } else {
    match direction {
      Direction::Forward => 0,
      Direction::Backward => len - 1,
    }
  };
  (0..len)
    .map(|step| match direction {
      Direction::Forward => (start + step) % len,
      Direction::Backward => (start + len - step) % len,
    })
    .find(|&index| matches(rows[index], &words))
}

/// Move the cursor of `block` to the match nearest `from` (a row index) in
/// `direction`. Returns whether a row matched.
pub fn jump(
  app: &mut App,
  block: ActiveBlock,
  query: &str,
  from: usize,
  direction: Direction,
) -> bool {
  let Some((rows, offset)) = rows(app, block) else {
    return false;
  };
  let Some(index) = next_match(&rows, query, from, direction) else {
    return false;
  };
  if let Some(cursor) = cursor(app, block) {
    *cursor = index + offset;
  }
  true
}

/// The row index (not the cursor) under the cursor of `block`.
pub fn current_row(app: &mut App, block: ActiveBlock) -> usize {
  let offset = rows(app, block).map_or(0, |(_, offset)| offset);
  cursor(app, block).map_or(0, |cursor| cursor.saturating_sub(offset))
}

/// Restore the cursor of `block` to a saved value.
pub fn set_cursor(app: &mut App, block: ActiveBlock, value: usize) {
  if let Some(cursor) = cursor(app, block) {
    *cursor = value;
  }
}

/// The raw cursor of `block`, to restore on Esc.
pub fn raw_cursor(app: &mut App, block: ActiveBlock) -> usize {
  cursor(app, block).map_or(0, |cursor| *cursor)
}

#[cfg(test)]
mod tests {
  use super::*;

  fn track(name: &str, artist: &str, album: &str) -> TrackInfo {
    let mut track = TrackInfo::from(&crate::core::test_helpers::full_track("0", name));
    track.name = name.into();
    track.artists = vec![artist.into()];
    track.album = album.into();
    track
  }

  #[test]
  fn every_word_must_occur_somewhere_in_the_row() {
    let tracks = [
      track("Windowlicker", "Aphex Twin", "Windowlicker"),
      track("Teardrop", "Massive Attack", "Mezzanine"),
      track("Angel", "Massive Attack", "Mezzanine"),
    ];
    let rows: Vec<&TrackInfo> = tracks.iter().collect();
    assert_eq!(
      next_match(&rows, "massive ANGEL", 0, Direction::Forward),
      Some(2)
    );
    assert_eq!(next_match(&rows, "mezz", 0, Direction::Forward), Some(1));
    assert_eq!(next_match(&rows, "mezz", 2, Direction::Forward), Some(2));
    assert_eq!(next_match(&rows, "mezz", 0, Direction::Backward), Some(2));
    assert_eq!(next_match(&rows, "nothing", 0, Direction::Forward), None);
    assert_eq!(next_match(&rows, "  ", 0, Direction::Forward), None);
  }

  #[test]
  fn the_walk_wraps_past_either_end() {
    let tracks = [
      track("A x", "", ""),
      track("B", "", ""),
      track("C x", "", ""),
    ];
    let rows: Vec<&TrackInfo> = tracks.iter().collect();
    assert_eq!(next_match(&rows, "x", 1, Direction::Forward), Some(2));
    assert_eq!(
      next_match(&rows, "x", 3, Direction::Forward),
      Some(0),
      "past the end wraps"
    );
    assert_eq!(
      next_match(&rows, "x", usize::MAX, Direction::Backward),
      Some(2)
    );
    assert_eq!(next_match(&rows, "x", 1, Direction::Backward), Some(0));
    assert_eq!(next_match(&rows, "x", 0, Direction::Backward), Some(0));
  }

  #[test]
  fn a_jump_moves_the_track_table_cursor_to_the_match() {
    let mut app = App::default();
    app.set_track_table(
      vec![track("One", "", ""), track("Two", "", "")],
      crate::core::app::TrackTableContext::SavedTracks,
    );
    assert!(jump(
      &mut app,
      ActiveBlock::TrackTable,
      "two",
      0,
      Direction::Forward
    ));
    assert_eq!(app.view.track_table_index, 1);
    assert!(!jump(
      &mut app,
      ActiveBlock::TrackTable,
      "three",
      0,
      Direction::Forward
    ));
    assert_eq!(app.view.track_table_index, 1, "no match leaves the cursor");
  }
}
