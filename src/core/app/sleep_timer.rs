use super::*;

/// Sleep-timer presets in minutes, cycled in this order before wrapping to off.
const SLEEP_TIMER_PRESETS_MIN: [u32; 5] = [15, 30, 45, 60, 90];

/// A running sleep timer. The preset is kept beside the deadline so cycling
/// to the next one does not depend on the remaining time, which drifts below
/// every preset almost at once.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct SleepTimer {
  minutes: u32,
  deadline: Instant,
}

/// The preset after `current`; off follows the last preset and precedes the
/// first. A value that is not a preset (a script can set any) ends the cycle.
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
  /// Start or replace the sleep timer; `0` minutes cancels it.
  pub(crate) fn start_sleep_timer(&mut self, minutes: u32) {
    if minutes == 0 {
      self.cancel_sleep_timer();
      return;
    }
    self.sleep_timer = Some(SleepTimer {
      minutes,
      deadline: Instant::now() + Duration::from_secs(u64::from(minutes) * 60),
    });
    self.display_revisions.bump(DisplayDomain::Playback);
    self.set_status_message(self.strings().status.app.sleep_timer_set(minutes), 4);
  }

  /// Cancel a running sleep timer; a no-op when none runs.
  pub(crate) fn cancel_sleep_timer(&mut self) {
    if self.sleep_timer.take().is_some() {
      self.display_revisions.bump(DisplayDomain::Playback);
      self.set_status_message(self.strings().status.app.sleep_timer_off, 3);
    }
  }

  /// Step to the next preset, or off after the last one.
  pub(crate) fn cycle_sleep_timer(&mut self) {
    match next_sleep_timer_preset(self.sleep_timer.map(|timer| timer.minutes)) {
      Some(minutes) => self.start_sleep_timer(minutes),
      None => self.cancel_sleep_timer(),
    }
  }

  /// Time left on the running sleep timer, for the playbar.
  pub fn sleep_timer_remaining(&self) -> Option<Duration> {
    self
      .sleep_timer
      .map(|timer| timer.deadline.saturating_duration_since(Instant::now()))
  }

  /// Retire an elapsed timer: pause through [`Action::Pause`], which never
  /// resumes playback that was already paused. Called from the tick.
  ///
  /// [`Action::Pause`]: crate::core::action::Action::Pause
  pub(super) fn expire_sleep_timer(&mut self) {
    let Some(timer) = self.sleep_timer else {
      return;
    };
    if Instant::now() < timer.deadline {
      return;
    }
    self.sleep_timer = None;
    self.display_revisions.bump(DisplayDomain::Playback);
    self.apply(crate::core::action::Action::Pause);
    self.set_status_message(self.strings().status.app.sleep_timer_elapsed, 6);
  }

  #[cfg(test)]
  pub(crate) fn force_sleep_timer_deadline(&mut self, deadline: Instant) {
    if let Some(timer) = self.sleep_timer.as_mut() {
      timer.deadline = deadline;
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::core::app::test_support::*;

  #[test]
  fn the_cycle_goes_through_every_preset_then_off() {
    assert_eq!(next_sleep_timer_preset(None), Some(15));
    assert_eq!(next_sleep_timer_preset(Some(15)), Some(30));
    assert_eq!(next_sleep_timer_preset(Some(60)), Some(90));
    assert_eq!(next_sleep_timer_preset(Some(90)), None);
    assert_eq!(next_sleep_timer_preset(Some(7)), None);
  }

  #[test]
  fn starting_sets_a_deadline_and_cycling_does_not_drift_with_the_countdown() {
    let mut app = make_app_simple();
    app.start_sleep_timer(30);
    let remaining = app.sleep_timer_remaining().expect("timer runs");
    assert!(remaining <= Duration::from_secs(30 * 60) && remaining > Duration::from_secs(29 * 60));
    app.force_sleep_timer_deadline(Instant::now() + Duration::from_secs(60));
    app.cycle_sleep_timer();
    let remaining = app.sleep_timer_remaining().expect("timer runs");
    assert!(remaining > Duration::from_secs(44 * 60), "{remaining:?}");
  }

  #[test]
  fn zero_minutes_and_cycling_past_the_last_preset_cancel() {
    let mut app = make_app_simple();
    app.start_sleep_timer(90);
    app.cycle_sleep_timer();
    assert!(app.sleep_timer_remaining().is_none());
    app.start_sleep_timer(15);
    app.start_sleep_timer(0);
    assert!(app.sleep_timer_remaining().is_none());
  }

  #[test]
  fn an_elapsed_timer_clears_itself_and_reports_it() {
    let mut app = make_app_simple();
    app.start_sleep_timer(15);
    app.force_sleep_timer_deadline(Instant::now() - Duration::from_secs(1));
    app.expire_sleep_timer();
    assert!(app.sleep_timer_remaining().is_none());
    assert_eq!(
      app.status_message(),
      Some("Sleep timer elapsed: playback paused")
    );
  }

  #[test]
  fn a_timer_not_yet_due_survives_the_tick() {
    let mut app = make_app_simple();
    app.start_sleep_timer(15);
    app.expire_sleep_timer();
    assert!(app.sleep_timer_remaining().is_some());
  }
}
