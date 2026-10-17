use super::*;

impl App {
  /// Whether a private session is currently requested.
  ///
  /// Runtime-only intent - this never reflects a value loaded from
  /// `config.yml`/`state.yml`, and a restart always reports `false` here
  /// regardless of what the session was doing before the restart.
  pub fn is_private_session(&self) -> bool {
    self.is_private_session
  }

  /// Toggles the private session intent and, when native streaming is
  /// active, pushes the new state to our own Connect device so the official
  /// Spotify clients see it too.
  ///
  /// A no-op on the Connect device when native streaming isn't active
  /// (feature disabled, no session, or no streaming player yet) - the local
  /// intent flag still flips either way, so the setting row and playbar
  /// indicator stay honest about what the user asked for.
  pub(crate) fn toggle_private_session(&mut self) {
    let is_private = !self.is_private_session;
    self.is_private_session = is_private;

    #[cfg(feature = "streaming")]
    if let Some(ref player) = self.streaming_player {
      if let Err(error) = player.set_private_session(is_private) {
        log::warn!("failed to update the Connect device's private session state: {error}");
      }
    }

    self.set_status_message(
      if is_private {
        "Private session on"
      } else {
        "Private session off"
      },
      3,
    );
  }
}
