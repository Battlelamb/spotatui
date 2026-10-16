use super::*;

/// Sleep-timer presets, in minutes, cycled in this order before wrapping back
/// to off - the same set the official Spotify client offers.
const SLEEP_TIMER_PRESETS_MIN: [u32; 4] = [15, 30, 45, 60];

/// A running sleep timer: the selected preset, kept so cycling to the next
/// one does not depend on the ever-decreasing remaining time, plus the
/// deadline that actually fires the pause.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct SleepTimer {
  minutes: u32,
  deadline: Instant,
}

/// The next sleep-timer duration after `current` in the preset cycle; `None`
/// (off) follows the last preset and precedes the first. Pure so the cycle
/// order is tested without an `App`.
pub fn next_sleep_timer_preset(current: Option<u32>) -> Option<u32> {
  match current {
    None => SLEEP_TIMER_PRESETS_MIN.first().copied(),
    Some(minutes) => SLEEP_TIMER_PRESETS_MIN
      .iter()
      .position(|&preset| preset == minutes)
      .and_then(|index| SLEEP_TIMER_PRESETS_MIN.get(index + 1))
      .copied(),
  }
}

impl App {
  /// Start (or replace) the sleep timer: playback pauses in `minutes` minutes.
  pub(crate) fn start_sleep_timer(&mut self, minutes: u32) {
    self.sleep_timer = Some(SleepTimer {
      minutes,
      deadline: Instant::now() + Duration::from_secs(u64::from(minutes) * 60),
    });
    self.display_revisions.bump(DisplayDomain::Playback);
    self.set_status_message(format!("Sleep timer: pausing in {minutes} min"), 4);
  }

  /// Cancel a running sleep timer; a no-op when none is set.
  pub(crate) fn cancel_sleep_timer(&mut self) {
    if self.sleep_timer.take().is_some() {
      self.display_revisions.bump(DisplayDomain::Playback);
      self.set_status_message("Sleep timer off", 3);
    }
  }

  /// The running timer's own preset, for cycling to the next one - not the
  /// remaining time, which drifts below every preset value almost
  /// immediately.
  pub fn sleep_timer_preset_minutes(&self) -> Option<u32> {
    self.sleep_timer.map(|timer| timer.minutes)
  }

  /// Time left on the running sleep timer, if one is set. No production
  /// caller yet (no playbar display in this slice) - kept test-only so it
  /// does not ship as dead code; a follow-up playbar indicator would make
  /// this `pub`.
  #[cfg(test)]
  pub(crate) fn sleep_timer_remaining(&self) -> Option<Duration> {
    self
      .sleep_timer
      .map(|timer| timer.deadline.saturating_duration_since(Instant::now()))
  }

  /// Backdate a running timer's deadline, for tests outside this module that
  /// need to simulate one coming due.
  #[cfg(test)]
  pub(crate) fn force_sleep_timer_deadline(&mut self, deadline: Instant) {
    if let Some(timer) = self.sleep_timer.as_mut() {
      timer.deadline = deadline;
    }
  }

  /// Retire an elapsed sleep timer: pause playback (through [`Action::Pause`],
  /// a no-op if already paused) and report it. Called from
  /// [`Self::update_on_tick`].
  pub(super) fn expire_sleep_timer(&mut self) {
    let Some(timer) = self.sleep_timer else {
      return;
    };
    if Instant::now() < timer.deadline {
      return;
    }
    self.sleep_timer = None;
    self.display_revisions.bump(DisplayDomain::Playback);
    self.apply(Action::Pause);
    self.set_status_message("Sleep timer elapsed — playback paused", 6);
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::core::app::test_support::*;

  #[test]
  fn the_cycle_goes_off_then_every_preset_then_back_to_off() {
    assert_eq!(next_sleep_timer_preset(None), Some(15));
    assert_eq!(next_sleep_timer_preset(Some(15)), Some(30));
    assert_eq!(next_sleep_timer_preset(Some(30)), Some(45));
    assert_eq!(next_sleep_timer_preset(Some(45)), Some(60));
    assert_eq!(next_sleep_timer_preset(Some(60)), None);
  }

  #[test]
  fn an_unknown_value_is_treated_as_the_end_of_the_cycle() {
    // Can't happen through the cycling key, but a scripted/MCP caller could
    // pass an arbitrary minute count - fail closed to "off" rather than
    // silently picking an unrelated preset.
    assert_eq!(next_sleep_timer_preset(Some(99)), None);
  }

  #[test]
  fn starting_the_timer_sets_a_deadline_in_the_future() {
    let mut app = make_app_simple();
    app.start_sleep_timer(30);
    assert_eq!(app.sleep_timer_preset_minutes(), Some(30));
    let remaining = app.sleep_timer_remaining().expect("timer is running");
    assert!(remaining <= Duration::from_secs(30 * 60));
    assert!(remaining > Duration::from_secs(29 * 60));
  }

  #[test]
  fn starting_the_timer_again_replaces_the_previous_one() {
    let mut app = make_app_simple();
    app.start_sleep_timer(60);
    app.start_sleep_timer(15);
    assert_eq!(app.sleep_timer_preset_minutes(), Some(15));
    let remaining = app.sleep_timer_remaining().expect("timer is running");
    assert!(remaining <= Duration::from_secs(15 * 60));
  }

  #[test]
  fn the_preset_used_for_cycling_does_not_drift_with_the_countdown() {
    let mut app = make_app_simple();
    app.start_sleep_timer(30);
    // Time passes, but the preset for the next Ctrl+T press stays 30 - the
    // remaining-time getter would read well under 30 by now.
    app.force_sleep_timer_deadline(Instant::now() - Duration::from_secs(10 * 60));
    assert_eq!(app.sleep_timer_preset_minutes(), Some(30));
  }

  #[test]
  fn cancelling_clears_the_timer() {
    let mut app = make_app_simple();
    app.start_sleep_timer(15);
    app.cancel_sleep_timer();
    assert!(app.sleep_timer_remaining().is_none());
    assert!(app.sleep_timer_preset_minutes().is_none());
  }

  #[test]
  fn cancelling_with_no_timer_running_is_a_no_op() {
    let mut app = make_app_simple();
    let status_before = app.status_message().map(str::to_string);
    app.cancel_sleep_timer();
    assert_eq!(app.status_message().map(str::to_string), status_before);
  }

  #[test]
  fn an_elapsed_timer_pauses_playback_and_clears_itself() {
    let mut app = make_app_simple();
    app.start_sleep_timer(15);
    app.force_sleep_timer_deadline(Instant::now() - Duration::from_secs(1));

    app.expire_sleep_timer();

    assert!(app.sleep_timer_remaining().is_none());
    assert_eq!(
      app.status_message(),
      Some("Sleep timer elapsed — playback paused")
    );
  }

  #[test]
  fn a_timer_not_yet_due_is_left_running_by_the_tick() {
    let mut app = make_app_simple();
    app.start_sleep_timer(15);

    app.expire_sleep_timer();

    assert!(app.sleep_timer_remaining().is_some());
  }

  #[test]
  fn with_no_timer_running_expiry_is_a_no_op() {
    let mut app = make_app_simple();
    let status_before = app.status_message().map(str::to_string);

    app.expire_sleep_timer();

    assert!(app.sleep_timer_remaining().is_none());
    assert_eq!(app.status_message().map(str::to_string), status_before);
  }
}
