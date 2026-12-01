use super::*;
use crate::core::action::Action;
use crate::core::command::{parse_command, Command};

/// What a command line leaves for the frontend after [`App::run_command`].
#[derive(Debug, Clone, PartialEq)]
pub enum CommandOutcome {
  /// Handled in full, or refused with a status message.
  Done,
  /// Show the search results for this text.
  Search(String),
  /// Open the help screen.
  Help,
  /// Leave the app.
  Quit,
}

impl App {
  /// Run one `:` command line. Errors and refusals become status messages.
  pub fn run_command(&mut self, input: &str) -> CommandOutcome {
    let command = match parse_command(input) {
      Ok(command) => command,
      Err(message) => {
        self.set_error_status_message(message, 4);
        return CommandOutcome::Done;
      }
    };
    match command {
      Command::Apply(action) => {
        self.apply(*action);
      }
      Command::SeekBy(offset) => match self.playback_position_ms() {
        Some(position) => {
          let target = (position as i64).saturating_add(offset).max(0);
          let target = self
            .playing_duration_ms()
            .map_or(target, |duration| target.min(i64::from(duration)));
          self.apply(Action::SeekTo(u32::try_from(target).unwrap_or(u32::MAX)));
        }
        None => self.set_status_message(self.strings().status.app.nothing_playing, 4),
      },
      Command::VolumeBy(step) => {
        let volume = (self.desired_volume() as i16 + step).clamp(0, 100) as u8;
        self.apply(Action::SetVolume(volume));
      }
      Command::Device(name) => self.transfer_to_device_named(&name),
      Command::SaveQueue(name) => self.save_queue_as_playlist(name),
      Command::Search(text) => return CommandOutcome::Search(text),
      Command::Logs => self.open_log_viewer(),
      Command::Sort(field) => self.sort_focused_list(field),
      Command::Theme(name) => self.switch_theme_preset(&name),
      Command::Refresh => {
        self.dispatch(IoEvent::GetCurrentPlayback);
        self.apply(Action::RefreshQueue);
        self.apply(Action::RefreshDevices);
      }
      Command::Reload => self.reload_config(),
      Command::Reconnect => self.reconnect_native_player(),
      Command::Logout => {
        // The file goes now, so quitting at once cannot outrun the pump; the
        // event drops the live session.
        #[cfg(feature = "spotify-session")]
        crate::infra::spotify::credentials::clear_cached_streaming_credentials(
          &crate::infra::spotify::credentials::get_default_cache_path(),
        );
        self.dispatch(IoEvent::ForgetSpotifyLogin);
        self.set_status_message(self.strings().status.app.logged_out, 10);
        return CommandOutcome::Quit;
      }
      Command::Help => return CommandOutcome::Help,
      Command::Quit => return CommandOutcome::Quit,
    }
    CommandOutcome::Done
  }

  /// Create a Spotify playlist from the queue slot's track and the native
  /// queue. Tracks of other sources cannot go in and are counted out loud.
  fn save_queue_as_playlist(&mut self, name: String) {
    let all: Vec<&TrackInfo> = self
      .queue_now_track()
      .into_iter()
      .chain(self.native_queue.iter())
      .collect();
    let uris: Vec<String> = all
      .iter()
      .filter_map(|track| track.uri.clone())
      .filter(|uri| uri.starts_with("spotify:track:"))
      .collect();
    if uris.is_empty() {
      self.set_status_message(self.strings().status.app.save_queue_empty, 4);
      return;
    }
    let skipped = all.len() - uris.len();
    self.apply(Action::CreatePlaylist {
      name,
      track_uris: uris,
    });
    if skipped > 0 {
      self.set_status_message(self.strings().status.app.save_queue_skipped(skipped), 5);
    }
  }

  /// Replace the settings with `config.yml` as it is on disk now. Engine
  /// settings that only apply at launch keep running as they started.
  fn reload_config(&mut self) {
    let mut fresh = crate::core::user_config::UserConfig::new();
    fresh.path_to_config = self.user_config.path_to_config.clone();
    match fresh.load_config() {
      Ok(_) => {
        self.user_config = fresh;
        self.refresh_language();
        self.view.help_menu_model = None;
        // Keys, theme and labels can all differ: every frontend redraws.
        for domain in DisplayDomain::ALL {
          self.display_revisions.bump(domain);
        }
        self.set_status_message(self.strings().status.app.config_reloaded, 3);
      }
      Err(error) => {
        let message = self
          .strings()
          .status
          .app
          .config_reload_failed(&error.to_string());
        self.set_error_status_message(message, 6);
      }
    }
  }

  /// Sort the list the focus is on; a field that list has no use for is refused.
  fn sort_focused_list(&mut self, field: crate::core::sort::SortField) {
    use crate::core::sort::SortContext;
    let context = match self.get_current_route().active_block {
      ActiveBlock::TrackTable => SortContext::PlaylistTracks,
      ActiveBlock::AlbumList => SortContext::SavedAlbums,
      ActiveBlock::Artists => SortContext::SavedArtists,
      ActiveBlock::RecentlyPlayed => SortContext::RecentlyPlayed,
      ActiveBlock::MyPlaylists => SortContext::SidebarPlaylists,
      _ => {
        self.set_status_message(self.strings().status.app.sort_unsupported, 4);
        return;
      }
    };
    if !context.available_fields().contains(&field) {
      self.set_status_message(self.strings().status.app.sort_unsupported, 4);
      return;
    }
    self.apply(Action::Sort { context, field });
  }

  /// Switch to the first preset whose name starts with `name`, case-insensitively.
  fn switch_theme_preset(&mut self, name: &str) {
    let wanted = name.to_lowercase();
    let preset = crate::core::theme::ThemePreset::all()
      .iter()
      .find(|preset| preset.name().to_lowercase().starts_with(&wanted));
    match preset {
      Some(preset) => {
        self.apply(Action::SetSetting {
          id: "theme.preset".to_string(),
          value: crate::core::action::SettingInput::Text(preset.name().to_string()),
        });
      }
      None => self.set_status_message(self.strings().status.app.theme_not_found(name), 4),
    }
  }

  /// Rebuild the native Spotify player in place, keeping the device.
  fn reconnect_native_player(&mut self) {
    #[cfg(feature = "streaming")]
    if self.streaming_player.is_some() && self.native_should_drive() {
      self.force_native_streaming_recovery(false);
      return;
    }
    self.set_status_message(self.strings().status.app.reconnect_unavailable, 4);
  }

  /// The known Connect device names, for completion.
  pub fn device_names(&self) -> Vec<String> {
    self
      .devices
      .as_ref()
      .map(|payload| {
        payload
          .devices
          .iter()
          .map(|device| device.name.clone())
          .collect()
      })
      .unwrap_or_default()
  }

  /// Transfer to the first known device whose name starts with `name`
  /// (case-insensitive); without one, fetch the list and say so.
  fn transfer_to_device_named(&mut self, name: &str) {
    let wanted = name.to_lowercase();
    let device = self.devices.as_ref().and_then(|payload| {
      payload
        .devices
        .iter()
        .find(|device| device.name.to_lowercase().starts_with(&wanted))
        .and_then(|device| device.id.clone())
    });
    match device {
      Some(device_id) => {
        self.apply(Action::TransferPlayback {
          device_id,
          persist: false,
        });
      }
      None => {
        self.apply(Action::RefreshDevices);
        self.set_status_message(self.strings().status.app.device_not_found(name), 4);
      }
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::core::app::test_support::*;

  #[test]
  fn a_bad_command_reports_its_usage_as_an_error() {
    let mut app = make_app_simple();
    assert_eq!(app.run_command("seek soon"), CommandOutcome::Done);
    assert!(app.status_message_is_error());
    assert!(app.status_message().unwrap().starts_with("seek:"));
  }

  #[test]
  fn frontend_commands_come_back_to_the_caller() {
    let mut app = make_app_simple();
    assert_eq!(app.run_command(":help"), CommandOutcome::Help);
    assert_eq!(app.run_command("quit"), CommandOutcome::Quit);
    assert_eq!(
      app.run_command("search boards of canada"),
      CommandOutcome::Search("boards of canada".into())
    );
  }

  #[test]
  fn sleep_through_the_command_line_starts_the_timer() {
    let mut app = make_app_simple();
    app.run_command("sleep 20");
    assert!(app.sleep_timer_remaining().is_some());
    app.run_command("sleep off");
    assert!(app.sleep_timer_remaining().is_none());
  }

  #[test]
  fn saving_an_empty_queue_says_so() {
    let mut app = make_app_simple();
    app.run_command("savequeue Mix");
    assert_eq!(
      app.status_message(),
      Some(app.strings().status.app.save_queue_empty)
    );
  }

  #[test]
  fn saving_the_queue_keeps_spotify_tracks_and_counts_the_rest() {
    let (mut app, rx) = session_free_app();
    app.native_queue = vec![
      queue_track(Some("spotify:track:0000000000000000000001"), "One"),
      queue_track(Some("file:///a.flac"), "Local"),
    ];
    app.run_command("savequeue Mix");
    match rx.try_recv() {
      Ok(IoEvent::CreateNewPlaylist(name, uris)) => {
        assert_eq!(name, "Mix");
        assert_eq!(
          uris,
          vec!["spotify:track:0000000000000000000001".to_string()]
        );
      }
      _other => panic!("expected CreateNewPlaylist"),
    }
    assert_eq!(
      app.status_message(),
      Some("1 track(s) from other sources were left out")
    );
  }

  #[test]
  fn an_unknown_device_refreshes_the_list_and_says_so() {
    let mut app = make_app_simple();
    app.run_command("device Kitchen");
    assert_eq!(app.status_message(), Some("No device named Kitchen"));
  }
}
