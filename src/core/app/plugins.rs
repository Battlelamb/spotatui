use super::*;

/// Data domains plugins can request through the scripting API. Each domain has
/// a generation counter in [`PluginDataGenerations`] that the network layer
/// bumps whenever it writes that domain to `App`, so the script engine can tell
/// "the data a plugin asked for has arrived" without a per-request completion
/// signal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginDataKind {
  Playlists,
  Queue,
  Search,
  SavedTracks,
  SavedAlbums,
  SavedShows,
  RecentlyPlayed,
  Devices,
  Lyrics,
}

impl PluginDataKind {
  pub const COUNT: usize = 9;

  pub fn index(self) -> usize {
    self as usize
  }
}

/// Per-domain write counters for plugin data requests. See [`PluginDataKind`].
#[derive(Debug, Default)]
pub struct PluginDataGenerations {
  counters: [u64; PluginDataKind::COUNT],
}

impl PluginDataGenerations {
  pub fn bump(&mut self, kind: PluginDataKind) {
    let slot = &mut self.counters[kind.index()];
    *slot = slot.wrapping_add(1);
  }

  // Only the scripting engine reads generations; the network layer just bumps.
  #[cfg_attr(not(feature = "scripting"), allow(dead_code))]
  pub fn get(&self, kind: PluginDataKind) -> u64 {
    self.counters[kind.index()]
  }
}

impl App {
  /// Queue a plugin command name to be executed by the scripting engine.
  #[cfg_attr(not(feature = "scripting"), allow(dead_code))]
  pub fn queue_plugin_command(&mut self, name: String) {
    self.pending_plugin_commands.push(name);
  }

  /// Show a plugin popup, resetting its scroll to the top.
  #[cfg_attr(not(feature = "scripting"), allow(dead_code))]
  pub(crate) fn show_plugin_popup(&mut self, popup: crate::core::plugin_api::PluginPopup) {
    self.plugin_popup = Some(popup);
    self.view.plugin_popup_scroll = 0;
  }

  /// Dismiss the plugin popup and reset its scroll.
  pub(crate) fn close_plugin_popup(&mut self) {
    self.plugin_popup = None;
    self.view.plugin_popup_scroll = 0;
  }

  /// Navigate to a registered plugin screen, resetting its scroll. A no-op
  /// push when the screen is already the current route (the scroll still
  /// resets, matching the historic behavior).
  #[cfg_attr(not(feature = "scripting"), allow(dead_code))]
  pub(crate) fn open_plugin_screen(&mut self, name: String) {
    if self.get_current_route().id != RouteId::PluginScreen(name.clone()) {
      self.push_navigation_stack(RouteId::PluginScreen(name), ActiveBlock::PluginScreen);
    }
    self.view.plugin_screen_scroll = 0;
  }
}

/// The plugin-screen name the log viewer uses; plugins cannot take it, since
/// their screens are registered under the plugin's own name.
pub const LOG_SCREEN: &str = "spotatui:logs";

/// The last `max_lines` lines of the newest `max_bytes` of a log, so a long
/// session never loads a large file.
pub fn log_tail(text: &[u8], max_lines: usize) -> Vec<String> {
  let text = String::from_utf8_lossy(text);
  let mut lines: Vec<String> = text
    .lines()
    .rev()
    .take(max_lines)
    .map(str::to_string)
    .collect();
  lines.reverse();
  lines
}

impl App {
  /// Show the tail of this session's log on a scrollable screen, newest last.
  pub(crate) fn open_log_viewer(&mut self) {
    use std::io::{Read, Seek, SeekFrom};
    const MAX_BYTES: u64 = 256 * 1024;
    const MAX_LINES: usize = 2000;
    let path = crate::core::paths::app_log_path();
    let read = std::fs::File::open(&path).and_then(|mut file| {
      let length = file.metadata()?.len();
      file.seek(SeekFrom::Start(length.saturating_sub(MAX_BYTES)))?;
      let mut bytes = Vec::new();
      file.take(MAX_BYTES).read_to_end(&mut bytes)?;
      Ok(bytes)
    });
    let theme = self.user_config.theme;
    let lines = match read {
      Ok(bytes) => log_tail(&bytes, MAX_LINES)
        .into_iter()
        .map(|text| {
          let fg = if text.contains("][ERROR]") {
            Some(theme.error_text)
          } else if text.contains("][WARN]") {
            Some(theme.hint)
          } else {
            None
          };
          crate::core::plugin_api::PopupLine {
            text,
            fg,
            bold: false,
            italic: false,
          }
        })
        .collect(),
      Err(error) => vec![crate::core::plugin_api::PopupLine {
        text: format!("{}: {error}", path.display()),
        fg: Some(theme.error_text),
        bold: false,
        italic: false,
      }],
    };
    let title = format!("{} — {}", self.strings().screens.logs_title, path.display());
    self.plugin_screens.insert(
      LOG_SCREEN.to_string(),
      crate::core::plugin_api::PluginScreenContent {
        title,
        widgets: vec![crate::core::plugin_api::PluginWidget::new(
          crate::core::plugin_api::PluginWidgetKind::Paragraph {
            lines,
            scroll: true,
          },
        )],
      },
    );
    self.open_plugin_screen(LOG_SCREEN.to_string());
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn the_log_tail_keeps_the_newest_lines_in_order() {
    assert_eq!(
      log_tail(b"a\nb\nc\n", 2),
      vec!["b".to_string(), "c".to_string()]
    );
    assert_eq!(log_tail(b"only", 5), vec!["only".to_string()]);
    assert!(log_tail(b"", 5).is_empty());
  }

  // These live here rather than in `core/action/tests.rs` because they must
  // seed the scroll fields to a nonzero value first, and `core/app/` is the
  // one place the `view_writes_outside_tui` gate exempts.

  #[test]
  fn show_plugin_popup_resets_the_scroll() {
    let (tx, _rx) = channel();
    let mut app = App::new(tx, UserConfig::new(), Some(SystemTime::now()));
    app.view.plugin_popup_scroll = 5;

    app.show_plugin_popup(crate::core::plugin_api::PluginPopup {
      title: "Hi".to_string(),
      lines: Vec::new(),
    });

    assert_eq!(
      app.plugin_popup.as_ref().map(|p| p.title.as_str()),
      Some("Hi")
    );
    assert_eq!(app.view.plugin_popup_scroll, 0);
  }

  #[test]
  fn close_plugin_popup_clears_the_popup_and_resets_the_scroll() {
    let (tx, _rx) = channel();
    let mut app = App::new(tx, UserConfig::new(), Some(SystemTime::now()));
    app.show_plugin_popup(crate::core::plugin_api::PluginPopup {
      title: "Hi".to_string(),
      lines: Vec::new(),
    });
    app.view.plugin_popup_scroll = 5;

    app.close_plugin_popup();

    assert!(app.plugin_popup.is_none());
    assert_eq!(app.view.plugin_popup_scroll, 0);
  }

  #[test]
  fn open_plugin_screen_resets_the_scroll_even_when_already_current() {
    let (tx, _rx) = channel();
    let mut app = App::new(tx, UserConfig::new(), Some(SystemTime::now()));

    app.view.plugin_screen_scroll = 4;
    app.open_plugin_screen("stats".to_string());
    assert_eq!(
      app.get_current_route().id,
      RouteId::PluginScreen("stats".to_string())
    );
    assert_eq!(app.view.plugin_screen_scroll, 0, "reset on the first open");

    // Re-opening the already-current screen must not stack a second frame,
    // but the scroll still resets (the historic behavior).
    app.view.plugin_screen_scroll = 4;
    app.open_plugin_screen("stats".to_string());
    assert_eq!(app.view.plugin_screen_scroll, 0, "reset on a re-open too");
    app.pop_navigation_stack();
    assert_eq!(
      app.get_current_route().id,
      RouteId::Home,
      "one pop suffices, so the re-open pushed no second frame"
    );
  }
}
