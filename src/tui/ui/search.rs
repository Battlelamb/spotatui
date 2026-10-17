use crate::core::app::{ActiveBlock, App, InputContext, SearchResultBlock};
use crate::tui::layout::COMPACT_TOP_ROW_THRESHOLD;
use crate::tui::theme::ThemeExt;
use ratatui::{
  layout::{Constraint, Layout, Rect},
  style::Style,
  text::{Span, Text},
  widgets::{Block, BorderType, Borders, Paragraph, Wrap},
  Frame,
};

use rspotify::model::PlayableItem;
use rspotify::prelude::Id;

use super::util::{
  draw_selectable_list, get_color, get_search_results_highlight_state, join_artist_names,
};

/// Draws the search input, Help button and Settings button into pre-split
/// areas (see `tui::layout::split_input_help_and_settings`). Splitting is
/// owned by `compute_main_layout` so mouse hit-testing always matches.
pub fn draw_input_and_help_box(
  f: &mut Frame<'_>,
  app: &App,
  input_area: Rect,
  help_area: Rect,
  settings_area: Rect,
) {
  let row_width = input_area
    .width
    .saturating_add(help_area.width)
    .saturating_add(settings_area.width);
  let compact_top_row = row_width < COMPACT_TOP_ROW_THRESHOLD;

  let current_route = app.get_current_route();

  let highlight_state = (
    current_route.active_block == ActiveBlock::Input,
    current_route.hovered_block == ActiveBlock::Input,
  );

  let show_loading = app.is_loading && app.user_config.behavior.show_loading_indicator;
  let border_type = if show_loading {
    BorderType::Double
  } else {
    BorderType::Rounded
  };

  let input_string: String = app.view.input.iter().collect();
  let lines = Text::from(input_string.clone());
  // Compute horizontal scroll so the cursor stays visible within the input box.
  // inner width = total width - 2 (for left and right borders)
  let inner_width = input_area.width.saturating_sub(2);
  let scroll_offset = if inner_width > 0 && app.view.input_cursor_position >= inner_width {
    app.view.input_cursor_position - inner_width + 1
  } else {
    0
  };
  app.view.input_scroll_offset.set(scroll_offset);

  let input_title = match app.view.input_context {
    InputContext::PlaylistTrackSearch => "Search Playlist",
    InputContext::SavedTrackSearch => "Search Liked Songs",
    InputContext::GlobalSearch => "Search",
  };

  let input = Paragraph::new(lines).scroll((0, scroll_offset)).block(
    Block::default()
      .borders(Borders::ALL)
      .border_type(border_type)
      .title(Span::styled(
        input_title,
        get_color(highlight_state, app.user_config.theme),
      ))
      .style(app.user_config.theme.base_style())
      .border_style(get_color(highlight_state, app.user_config.theme)),
  );
  f.render_widget(input, input_area);

  let help_content = if show_loading {
    (app.user_config.theme.hint, "...")
  } else if compact_top_row {
    (app.user_config.theme.inactive, "?")
  } else {
    (app.user_config.theme.inactive, "Type ?")
  };

  let block = Block::default()
    .title(Span::styled(
      "Help",
      Style::default().fg(help_content.0.into()),
    ))
    .borders(Borders::ALL)
    .border_type(BorderType::Rounded)
    .border_style(Style::default().fg(help_content.0.into()));

  let lines = Text::from(help_content.1);
  let help = Paragraph::new(lines).block(block).style(
    Style::default()
      .fg(help_content.0.into())
      .bg(app.user_config.theme.background.into()),
  );
  f.render_widget(help, help_area);

  let settings_keybind_string = app
    .effective_open_settings_key()
    .to_string()
    .trim_matches(|c| c == '<' || c == '>')
    .to_string();
  let settings_hint = if compact_top_row {
    settings_keybind_string
  } else {
    format!("Type {}", settings_keybind_string)
  };
  let settings_color = app.user_config.theme.inactive;
  let settings_block = Block::default()
    .title(Span::styled(
      "Settings",
      Style::default().fg(settings_color.into()),
    ))
    .borders(Borders::ALL)
    .border_type(BorderType::Rounded)
    .border_style(Style::default().fg(settings_color.into()));

  let settings = Paragraph::new(settings_hint).block(settings_block).style(
    Style::default()
      .fg(settings_color.into())
      .bg(app.user_config.theme.background.into()),
  );
  f.render_widget(settings, settings_area);
}

/// Internet-radio search results: one full-area station list instead of the
/// five-block Spotify layout (a directory search returns only stations, so
/// Artists/Albums/Playlists/Podcasts would all be dead panels). Backed by the
/// same `SongSearch` block/index as the songs list so selection and Enter
/// share the existing machinery.
fn draw_radio_station_results(f: &mut Frame<'_>, app: &App, layout_chunk: Rect) {
  let stations: Vec<String> = match &app.search_results().tracks {
    Some(tracks) => tracks
      .items
      .iter()
      .map(|station| {
        let mut row = format!("\u{1F4FB} {}", station.name);
        // Genre tags land in `artists`, the country/codec/bitrate summary in
        // `album` (see infra::radio::station_to_track_info); both optional.
        if !station.artists.is_empty() {
          row += &format!(" - {}", station.artists.join(", "));
        }
        if !station.album.is_empty() {
          row += &format!("  ({})", station.album);
        }
        row
      })
      .collect(),
    None => vec![],
  };

  draw_selectable_list(
    f,
    app,
    layout_chunk,
    "Radio Stations",
    &stations,
    get_search_results_highlight_state(app, SearchResultBlock::SongSearch),
    app.view.search_selected_tracks_index,
    &app.view.search_tracks_scroll_offset,
  );
}

/// A group panel's title with its result count, e.g. `"Songs (42)"`. The
/// count is the server-reported total, not just the current page's length,
/// so it stays meaningful once the user scrolls past the first page.
fn titled(name: &str, total: u32) -> String {
  format!("{name} ({total})")
}

fn search_songs(app: &App) -> (Vec<String>, u32) {
  let currently_playing_id = app
    .current_playback_context
    .clone()
    .and_then(|context| {
      context.item.and_then(|item| match item {
        PlayableItem::Track(track) => track.id.map(|id| id.id().to_string()),
        PlayableItem::Episode(episode) => Some(episode.id.id().to_string()),
        _ => None,
      })
    })
    .unwrap_or_default();

  match &app.search_results().tracks {
    Some(tracks) => (
      tracks
        .items
        .iter()
        .map(|item| {
          let mut song_name = "".to_string();
          let id = item.id.clone().unwrap_or_default();
          if currently_playing_id == id {
            song_name += "▶ "
          }
          if app.liked_song_ids_set().contains(&id) {
            song_name += &app.user_config.padded_liked_icon();
          }

          song_name += &item.name;
          song_name += &format!(" - {}", item.artists.join(", "));
          song_name
        })
        .collect(),
      tracks.total,
    ),
    None => (vec![], 0),
  }
}

fn search_artists(app: &App) -> (Vec<String>, u32) {
  match &app.search_results().artists {
    Some(artists) => (
      artists
        .items
        .iter()
        .map(|item| {
          let mut artist = String::new();
          if let Some(ref id) = item.id {
            if app.followed_artist_ids_set().contains(id.as_str()) {
              artist.push_str(&app.user_config.padded_liked_icon());
            }
          }
          artist.push_str(&item.name);
          artist
        })
        .collect(),
      artists.total,
    ),
    None => (vec![], 0),
  }
}

fn search_albums(app: &App) -> (Vec<String>, u32) {
  match &app.search_results().albums {
    Some(albums) => (
      albums
        .items
        .iter()
        .map(|item| {
          let mut album_artist = String::new();
          if let Some(ref id) = item.id {
            if app.saved_album_ids_set().contains(id.as_str()) {
              album_artist.push_str(&app.user_config.padded_liked_icon());
            }
          }
          album_artist.push_str(&format!(
            "{} - {} ({})",
            item.name,
            join_artist_names(&item.artists),
            item.album_type.as_deref().unwrap_or("unknown")
          ));
          album_artist
        })
        .collect(),
      albums.total,
    ),
    None => (vec![], 0),
  }
}

fn search_playlists(app: &App) -> (Vec<String>, u32) {
  match &app.search_results().playlists {
    Some(playlists) => (
      playlists
        .items
        .iter()
        .map(|item| item.name.clone())
        .collect(),
      playlists.total,
    ),
    None => (vec![], 0),
  }
}

fn search_podcasts(app: &App) -> (Vec<String>, u32) {
  match &app.search_results().shows {
    Some(podcasts) => (
      podcasts
        .items
        .iter()
        .map(|item| {
          let mut show_name = String::new();
          if let Some(ref id) = item.id {
            if app.saved_show_ids_set().contains(id.as_str()) {
              show_name.push_str(&app.user_config.padded_liked_icon());
            }
          }
          show_name.push_str(&item.name);
          show_name
        })
        .collect(),
      podcasts.total,
    ),
    None => (vec![], 0),
  }
}

fn draw_playlists_panel(
  f: &mut Frame<'_>,
  app: &App,
  area: Rect,
  playlists: &[String],
  total: u32,
) {
  if playlists.is_empty() {
    let warning_text = "Cannot display Spotify created playlists. Try a more specific search to find user-created playlists.";
    let warning_paragraph = Paragraph::new(warning_text)
      .wrap(Wrap { trim: true })
      .style(Style::default().fg(app.user_config.theme.hint.into()))
      .block(
        Block::default()
          .title(Span::styled(
            "Playlists",
            get_color(
              get_search_results_highlight_state(app, SearchResultBlock::PlaylistSearch),
              app.user_config.theme,
            ),
          ))
          .borders(Borders::ALL)
          .border_style(get_color(
            get_search_results_highlight_state(app, SearchResultBlock::PlaylistSearch),
            app.user_config.theme,
          )),
      );
    f.render_widget(warning_paragraph, area);
  } else {
    draw_selectable_list(
      f,
      app,
      area,
      &titled("Playlists", total),
      playlists,
      get_search_results_highlight_state(app, SearchResultBlock::PlaylistSearch),
      app.view.search_selected_playlists_index,
      &app.view.search_playlists_scroll_offset,
    );
  }
}

/// With a block drilled into (`search_selected_block != Empty`), the search
/// screen hides the other four groups and expands the selected one to the
/// full content area — a type filter that falls out of the existing
/// selected/hovered cursors instead of new persisted state.
fn draw_focused_panel(f: &mut Frame<'_>, app: &App, area: Rect, block: &SearchResultBlock) {
  let hint = " — Esc: show all groups";
  match block {
    SearchResultBlock::SongSearch => {
      let highlight_state = get_search_results_highlight_state(app, SearchResultBlock::SongSearch);
      let (songs, total) = search_songs(app);
      draw_selectable_list(
        f,
        app,
        area,
        &format!("{}{hint}", titled("Songs", total)),
        &songs,
        highlight_state,
        app.view.search_selected_tracks_index,
        &app.view.search_tracks_scroll_offset,
      );
    }
    SearchResultBlock::ArtistSearch => {
      let highlight_state =
        get_search_results_highlight_state(app, SearchResultBlock::ArtistSearch);
      let (artists, total) = search_artists(app);
      draw_selectable_list(
        f,
        app,
        area,
        &format!("{}{hint}", titled("Artists", total)),
        &artists,
        highlight_state,
        app.view.search_selected_artists_index,
        &app.view.search_artists_scroll_offset,
      );
    }
    SearchResultBlock::AlbumSearch => {
      let highlight_state = get_search_results_highlight_state(app, SearchResultBlock::AlbumSearch);
      let (albums, total) = search_albums(app);
      draw_selectable_list(
        f,
        app,
        area,
        &format!("{}{hint}", titled("Albums", total)),
        &albums,
        highlight_state,
        app.view.search_selected_album_index,
        &app.view.search_albums_scroll_offset,
      );
    }
    SearchResultBlock::PlaylistSearch => {
      let (playlists, total) = search_playlists(app);
      draw_playlists_panel(f, app, area, &playlists, total);
    }
    SearchResultBlock::ShowSearch => {
      let highlight_state = get_search_results_highlight_state(app, SearchResultBlock::ShowSearch);
      let (podcasts, total) = search_podcasts(app);
      draw_selectable_list(
        f,
        app,
        area,
        &format!("{}{hint}", titled("Podcasts", total)),
        &podcasts,
        highlight_state,
        app.view.search_selected_shows_index,
        &app.view.search_shows_scroll_offset,
      );
    }
    SearchResultBlock::Empty => {}
  }
}

pub fn draw_search_results(f: &mut Frame<'_>, app: &App, layout_chunk: Rect) {
  if app.active_source == crate::core::source::Source::Radio {
    draw_radio_station_results(f, app, layout_chunk);
    return;
  }

  if app.view.search_selected_block != SearchResultBlock::Empty {
    draw_focused_panel(f, app, layout_chunk, &app.view.search_selected_block);
    return;
  }

  let [song_artist_area, albums_playlist_area, podcasts_area] =
    layout_chunk.layout(&Layout::vertical([
      Constraint::Percentage(35),
      Constraint::Percentage(35),
      Constraint::Percentage(25),
    ]));

  {
    let [songs_area, artists_area] = song_artist_area.layout(&Layout::horizontal([
      Constraint::Percentage(50),
      Constraint::Percentage(50),
    ]));

    let (songs, songs_total) = search_songs(app);
    draw_selectable_list(
      f,
      app,
      songs_area,
      &titled("Songs", songs_total),
      &songs,
      get_search_results_highlight_state(app, SearchResultBlock::SongSearch),
      app.view.search_selected_tracks_index,
      &app.view.search_tracks_scroll_offset,
    );

    let (artists, artists_total) = search_artists(app);
    draw_selectable_list(
      f,
      app,
      artists_area,
      &titled("Artists", artists_total),
      &artists,
      get_search_results_highlight_state(app, SearchResultBlock::ArtistSearch),
      app.view.search_selected_artists_index,
      &app.view.search_artists_scroll_offset,
    );
  }

  {
    let [albums_area, playlist_area] = albums_playlist_area.layout(&Layout::horizontal([
      Constraint::Percentage(50),
      Constraint::Percentage(50),
    ]));

    let (albums, albums_total) = search_albums(app);
    draw_selectable_list(
      f,
      app,
      albums_area,
      &titled("Albums", albums_total),
      &albums,
      get_search_results_highlight_state(app, SearchResultBlock::AlbumSearch),
      app.view.search_selected_album_index,
      &app.view.search_albums_scroll_offset,
    );

    let (playlists, playlists_total) = search_playlists(app);
    draw_playlists_panel(f, app, playlist_area, &playlists, playlists_total);
  }

  {
    let (podcasts, podcasts_total) = search_podcasts(app);
    draw_selectable_list(
      f,
      app,
      podcasts_area,
      &titled("Podcasts", podcasts_total),
      &podcasts,
      get_search_results_highlight_state(app, SearchResultBlock::ShowSearch),
      app.view.search_selected_shows_index,
      &app.view.search_shows_scroll_offset,
    );
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::core::pagination::Paged;
  use crate::core::plugin_api::TrackInfo;
  use crate::core::source::Source;
  use ratatui::{backend::TestBackend, Terminal};

  fn rendered(app: &App, area: Rect) -> String {
    let mut terminal = Terminal::new(TestBackend::new(area.width, area.height)).unwrap();
    terminal
      .draw(|f| draw_search_results(f, app, area))
      .unwrap();
    let buffer = terminal.backend().buffer();
    (0..area.height)
      .flat_map(|y| (0..area.width).map(move |x| (x, y)))
      .filter_map(|(x, y)| buffer.cell((x, y)).map(|c| c.symbol().to_string()))
      .collect()
  }

  fn station(name: &str, tags: Vec<String>, summary: &str) -> TrackInfo {
    TrackInfo {
      uri: Some(format!("radio:https://example.com/{name}")),
      name: name.to_string(),
      artists: tags,
      album: summary.to_string(),
      duration_ms: 0,
      id: None,
      album_id: None,
      artist_refs: vec![],
      is_playable: true,
      is_local: false,
      track_number: 0,
      explicit: false,
      image_url: None,
      release_date: None,
    }
  }

  /// Radio search results must render as one full-area Stations panel, not
  /// the five-block Spotify layout with stations shoved under "Songs".
  #[test]
  fn radio_results_render_single_station_panel() {
    let mut app = App::default();
    app.active_source = Source::Radio;
    app.set_search_results(crate::core::app::SearchResult {
      tracks: Some(Paged {
        items: vec![
          station(
            "Groove Salad",
            vec!["ambient".to_string(), "chillout".to_string()],
            "US \u{2022} MP3 \u{2022} 128 kbps",
          ),
          station("Bare FM", vec![], ""),
        ],
        total: 2,
        ..Default::default()
      }),
      ..Default::default()
    });

    let content = rendered(&app, Rect::new(0, 0, 90, 30));

    assert!(
      content.contains("Radio Stations"),
      "panel title should be Radio Stations: {content}"
    );
    assert!(
      content.contains("Groove Salad - ambient, chillout"),
      "station rows should show name and tags: {content}"
    );
    for spotify_panel in ["Songs", "Artists", "Albums", "Playlists", "Podcasts"] {
      assert!(
        !content.contains(spotify_panel),
        "{spotify_panel} panel must not render under Radio: {content}"
      );
    }
    assert!(
      !content.contains("Bare FM -"),
      "a station without tags must not render a dangling separator: {content}"
    );
  }

  /// The Spotify layout is untouched for the default source.
  #[test]
  fn spotify_results_still_render_five_blocks() {
    let app = App::default();
    let content = rendered(&app, Rect::new(0, 0, 90, 30));
    for spotify_panel in ["Songs", "Artists", "Albums", "Playlists", "Podcasts"] {
      assert!(
        content.contains(spotify_panel),
        "{spotify_panel} panel should render under Spotify: {content}"
      );
    }
  }

  fn song(id: &str, name: &str) -> TrackInfo {
    TrackInfo {
      uri: Some(format!("spotify:track:{id}")),
      name: name.to_string(),
      artists: vec!["Someone".to_string()],
      album: "Album".to_string(),
      duration_ms: 1000,
      id: Some(id.to_string()),
      album_id: None,
      artist_refs: vec![],
      is_playable: true,
      is_local: false,
      track_number: 1,
      explicit: false,
      image_url: None,
      release_date: None,
    }
  }

  fn app_with_two_songs() -> App {
    let mut app = App::default();
    app.set_search_results(crate::core::app::SearchResult {
      query: Some("test".to_string()),
      tracks: Some(Paged {
        items: vec![song("1", "Song A"), song("2", "Song B")],
        total: 42,
        ..Default::default()
      }),
      ..Default::default()
    });
    app
  }

  /// Each group's panel title names the server-reported total, not just the
  /// current page length, so a long result set still reads correctly once
  /// scrolled past the first page.
  #[test]
  fn panel_titles_show_the_result_count() {
    let app = app_with_two_songs();
    let content = rendered(&app, Rect::new(0, 0, 90, 30));
    assert!(
      content.contains("Songs (42)"),
      "Songs title should show the search total, not the page length: {content}"
    );
    assert!(
      content.contains("Artists (0)"),
      "an empty group should show a (0) count: {content}"
    );
  }

  /// Drilling into a group (`search_selected_block` set, as Enter on a
  /// hovered block already does) hides the other four groups and expands the
  /// selected one — the type filter asked for in SPO-21, built on the
  /// existing selected/hovered cursors instead of new persisted state.
  #[test]
  fn selecting_a_block_hides_the_other_groups_and_shows_a_back_hint() {
    let mut app = app_with_two_songs();
    app.view.search_selected_block = SearchResultBlock::SongSearch;
    app.view.search_selected_tracks_index = Some(0);

    let content = rendered(&app, Rect::new(0, 0, 90, 30));

    assert!(
      content.contains("Songs (42)"),
      "the focused group keeps its title and count: {content}"
    );
    assert!(
      content.contains("Esc"),
      "a hint for returning to the grid should be visible: {content}"
    );
    for hidden_panel in ["Artists (0)", "Albums (0)", "Podcasts (0)"] {
      assert!(
        !content.contains(hidden_panel),
        "{hidden_panel} must not render while a group is focused: {content}"
      );
    }
  }

  /// With no block selected, the grid (all five groups with counts) renders
  /// as before — focus mode only replaces it once a group is drilled into.
  #[test]
  fn with_nothing_selected_the_grid_still_shows_every_group() {
    let app = app_with_two_songs();
    assert_eq!(app.view.search_selected_block, SearchResultBlock::Empty);
    let content = rendered(&app, Rect::new(0, 0, 90, 30));
    for panel in ["Songs (42)", "Artists (0)", "Albums (0)", "Podcasts (0)"] {
      assert!(
        content.contains(panel),
        "{panel} should still render in the grid: {content}"
      );
    }
  }

  fn rendered_input(app: &App, area: Rect) -> String {
    let mut terminal = Terminal::new(TestBackend::new(area.width, area.height)).unwrap();
    terminal
      .draw(|f| {
        draw_input_and_help_box(
          f,
          app,
          area,
          // The help and settings boxes only matter for the compact-row
          // decision; the title under test is on the input box itself.
          Rect::new(0, 0, 0, 0),
          Rect::new(0, 0, 0, 0),
        )
      })
      .unwrap();
    let buffer = terminal.backend().buffer();
    (0..area.height)
      .flat_map(|y| (0..area.width).map(move |x| (x, y)))
      .filter_map(|(x, y)| buffer.cell((x, y)).map(|c| c.symbol().to_string()))
      .collect()
  }

  /// The input box title names the search it feeds, so a saved-track search is
  /// not mistaken for a global one.
  #[test]
  fn saved_track_search_input_titles_the_box() {
    let mut app = App::default();
    app.view.input_context = InputContext::SavedTrackSearch;
    app.view.input = "cherry".chars().collect();

    let content = rendered_input(&app, Rect::new(0, 0, 40, 3));

    assert!(
      content.contains("Search Liked Songs"),
      "the input box should title the saved-track search: {content}"
    );
    assert!(
      !content.contains("Search Playlist"),
      "the saved-track search is not the playlist one: {content}"
    );
  }
}
