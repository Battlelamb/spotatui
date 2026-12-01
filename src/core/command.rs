//! The `:` command line: a frontend-neutral parser from typed text to what it
//! asks for. Parsing is pure; `App::run_command` carries the result out.

use crate::core::action::{Action, NavTarget, RepeatSetting};
use crate::core::source::Source;

/// What one command line asks for.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
  /// A plain action, applied as is (boxed: `Action` dwarfs the other variants).
  Apply(Box<Action>),
  /// Seek by a signed offset from the current position, in milliseconds.
  SeekBy(i64),
  /// Change the volume by a signed number of percentage points.
  VolumeBy(i16),
  /// Run a search in the active source; the frontend shows the results.
  Search(String),
  /// Transfer playback to the first device whose name starts with this text.
  Device(String),
  /// Save the playing queue item and the queue as a new Spotify playlist.
  SaveQueue(String),
  /// Show this session's log.
  Logs,
  /// Read `config.yml` again.
  Reload,
  /// Rebuild spotatui's own Spotify player (a new audio output or a stuck session).
  Reconnect,
  /// Forget the saved Spotify login, then offer to quit.
  Logout,
  /// Sort the focused list by this field.
  Sort(crate::core::sort::SortField),
  /// Switch to the first theme preset whose name starts with this text.
  Theme(String),
  /// Fetch the playback, the queue and the devices again.
  Refresh,
  /// Frontend-owned: open the help screen.
  Help,
  /// Frontend-owned: leave the app.
  Quit,
}

/// Every verb with its arguments, for completion and the help line.
pub const COMMANDS: &[(&str, &str)] = &[
  ("play", "resume playback"),
  ("pause", "pause playback"),
  ("toggle", "play or pause"),
  ("stop", "pause and rewind to the start"),
  ("next", "next track"),
  ("previous", "previous track"),
  ("seek", "seek [+|-]TIME, e.g. 1:30, +10, -5s, 2m"),
  ("volume", "volume N | +N | -N"),
  ("mute", "mute or restore the volume"),
  ("shuffle", "shuffle [on|off]"),
  ("repeat", "repeat [off|context|track]"),
  ("like", "save or unsave the playing item"),
  ("queue", "open the queue"),
  ("clear", "clear the queue"),
  (
    "savequeue",
    "savequeue NAME: save the queue as a new Spotify playlist",
  ),
  ("search", "search TEXT"),
  ("open", "open a Spotify link or URI"),
  ("sleep", "sleep MINUTES | off"),
  ("jump", "move the list cursor to the playing track"),
  ("album", "open the playing album"),
  ("artist", "open the playing artist"),
  ("context", "open the playing context"),
  (
    "focus",
    "focus queue|lyrics|devices|settings|help|recent|party|visualizer|mini|home",
  ),
  (
    "source",
    "source spotify|local|subsonic|radio|youtube|qobuz",
  ),
  ("device", "device NAME"),
  ("recap", "generate the listening recap"),
  ("logs", "show this session's log"),
  ("reload", "read config.yml again (keys, theme, behavior)"),
  ("reconnect", "rebuild spotatui's own Spotify player"),
  ("logout", "forget the saved Spotify login"),
  (
    "sort",
    "sort name|added|artist|album|duration|released|default: sort the focused list",
  ),
  ("theme", "theme NAME: switch the theme preset"),
  (
    "newplaylist",
    "newplaylist NAME: create an empty Spotify playlist",
  ),
  ("add", "add the playing track to a playlist"),
  ("refresh", "fetch the playback, queue and devices again"),
  ("help", "show every key"),
  ("quit", "leave spotatui"),
];

const FOCUS_TARGETS: &[(&str, NavTarget)] = &[
  ("queue", NavTarget::Queue),
  ("lyrics", NavTarget::Lyrics),
  ("devices", NavTarget::Devices),
  ("settings", NavTarget::Settings),
  ("help", NavTarget::Help),
  ("recent", NavTarget::RecentlyPlayed),
  ("party", NavTarget::Party),
  ("visualizer", NavTarget::Analysis),
  ("mini", NavTarget::MiniPlayer),
  ("home", NavTarget::Home),
];

const SORT_FIELDS: &[(&str, crate::core::sort::SortField)] = &[
  ("default", crate::core::sort::SortField::Default),
  ("name", crate::core::sort::SortField::Name),
  ("title", crate::core::sort::SortField::Name),
  ("added", crate::core::sort::SortField::DateAdded),
  ("artist", crate::core::sort::SortField::Artist),
  ("album", crate::core::sort::SortField::Album),
  ("duration", crate::core::sort::SortField::Duration),
  ("released", crate::core::sort::SortField::ReleaseDate),
];

const SOURCES: &[(&str, Source)] = &[
  ("spotify", Source::Spotify),
  ("local", Source::Local),
  ("subsonic", Source::Subsonic),
  ("radio", Source::Radio),
  ("youtube", Source::YouTube),
  ("qobuz", Source::Qobuz),
  ("applemusic", Source::AppleMusic),
];

const ALIASES: &[(&str, &str)] = &[
  ("playpause", "toggle"),
  ("pp", "toggle"),
  ("prev", "previous"),
  ("vol", "volume"),
  ("loop", "repeat"),
  ("save", "like"),
  ("goto", "focus"),
  ("q", "quit"),
  ("x", "quit"),
];

/// Parse one command line; a leading `:` is optional. The error is the
/// English usage text of the verb, or names the unknown verb.
pub fn parse_command(input: &str) -> Result<Command, String> {
  let text = input.trim().trim_start_matches(':').trim();
  let (verb, arg) = match text.split_once(char::is_whitespace) {
    Some((verb, arg)) => (verb, arg.trim()),
    None => (text, ""),
  };
  let verb = verb.to_lowercase();
  let verb = ALIASES
    .iter()
    .find(|(alias, _)| *alias == verb)
    .map_or(verb.as_str(), |(_, verb)| verb);
  let usage = || {
    COMMANDS.iter().find(|(name, _)| *name == verb).map_or_else(
      || format!("Unknown command: {verb}"),
      |(name, what)| format!("{name}: {what}"),
    )
  };
  let no_arg = |command: Command| {
    if arg.is_empty() {
      Ok(command)
    } else {
      Err(usage())
    }
  };
  match verb {
    "" => Err("Type a command, Tab completes it".to_string()),
    "play" => no_arg(Command::Apply(Box::new(Action::Play))),
    "pause" => no_arg(Command::Apply(Box::new(Action::Pause))),
    "toggle" => no_arg(Command::Apply(Box::new(Action::TogglePlayback))),
    "stop" => no_arg(Command::Apply(Box::new(Action::Stop))),
    "next" => no_arg(Command::Apply(Box::new(Action::NextTrack))),
    "previous" => no_arg(Command::Apply(Box::new(Action::PreviousTrack))),
    "mute" => no_arg(Command::Apply(Box::new(Action::ToggleMute))),
    "like" => no_arg(Command::Apply(Box::new(Action::ToggleSaveCurrentItem))),
    "queue" => no_arg(Command::Apply(Box::new(Action::Navigate(NavTarget::Queue)))),
    "clear" => no_arg(Command::Apply(Box::new(Action::ClearQueue))),
    "jump" => no_arg(Command::Apply(Box::new(Action::JumpToPlayingTrack))),
    "album" => no_arg(Command::Apply(Box::new(Action::JumpToAlbum))),
    "artist" => no_arg(Command::Apply(Box::new(Action::JumpToArtist))),
    "context" => no_arg(Command::Apply(Box::new(Action::JumpToContext))),
    "recap" => no_arg(Command::Apply(Box::new(Action::GenerateRecap))),
    "help" => no_arg(Command::Help),
    "logs" | "log" => no_arg(Command::Logs),
    "reload" => no_arg(Command::Reload),
    "reconnect" => no_arg(Command::Reconnect),
    "logout" => no_arg(Command::Logout),
    "refresh" => no_arg(Command::Refresh),
    "add" => no_arg(Command::Apply(Box::new(Action::OpenAddPlayingTrackDialog))),
    "newplaylist" if !arg.is_empty() => Ok(Command::Apply(Box::new(Action::CreatePlaylist {
      name: arg.to_string(),
      track_uris: Vec::new(),
    }))),
    "theme" if !arg.is_empty() => Ok(Command::Theme(arg.to_string())),
    "sort" => lookup(SORT_FIELDS, arg)
      .map(Command::Sort)
      .ok_or_else(usage),
    "quit" => no_arg(Command::Quit),
    "seek" => parse_seek(arg).ok_or_else(usage),
    "volume" => parse_volume(arg).ok_or_else(usage),
    "shuffle" => match arg.to_lowercase().as_str() {
      "" => Ok(Command::Apply(Box::new(Action::ToggleShuffle))),
      "on" | "true" | "1" => Ok(Command::Apply(Box::new(Action::SetShuffle(true)))),
      "off" | "false" | "0" => Ok(Command::Apply(Box::new(Action::SetShuffle(false)))),
      _ => Err(usage()),
    },
    "repeat" => match arg.to_lowercase().as_str() {
      "" => Ok(Command::Apply(Box::new(Action::CycleRepeat))),
      "off" | "none" => Ok(Command::Apply(Box::new(Action::SetRepeat(
        RepeatSetting::Off,
      )))),
      "context" | "all" | "list" | "playlist" | "queue" => Ok(Command::Apply(Box::new(
        Action::SetRepeat(RepeatSetting::Context),
      ))),
      "track" | "one" | "single" | "once" => Ok(Command::Apply(Box::new(Action::SetRepeat(
        RepeatSetting::Track,
      )))),
      _ => Err(usage()),
    },
    "search" if !arg.is_empty() => Ok(Command::Search(arg.to_string())),
    "open" if !arg.is_empty() => Ok(Command::Apply(Box::new(Action::OpenSpotifyLink(
      arg.to_string(),
    )))),
    "device" if !arg.is_empty() => Ok(Command::Device(arg.to_string())),
    "savequeue" if !arg.is_empty() => Ok(Command::SaveQueue(arg.to_string())),
    "sleep" => match arg.to_lowercase().as_str() {
      "" => Ok(Command::Apply(Box::new(Action::CycleSleepTimer))),
      "off" | "0" | "cancel" => Ok(Command::Apply(Box::new(Action::SetSleepTimer(None)))),
      minutes => minutes
        .trim_end_matches(['m', 'i', 'n'])
        .parse::<u32>()
        .ok()
        .filter(|minutes| (1..=24 * 60).contains(minutes))
        .map(|minutes| Command::Apply(Box::new(Action::SetSleepTimer(Some(minutes)))))
        .ok_or_else(usage),
    },
    "focus" => lookup(FOCUS_TARGETS, arg)
      .map(|target| Command::Apply(Box::new(Action::Navigate(target))))
      .ok_or_else(usage),
    "source" => lookup(SOURCES, arg)
      .map(|source| Command::Apply(Box::new(Action::SelectSource(source))))
      .ok_or_else(usage),
    _ => Err(usage()),
  }
}

/// A unique prefix match, case-insensitive.
fn lookup<T: Copy>(table: &[(&str, T)], arg: &str) -> Option<T> {
  let arg = arg.to_lowercase();
  if arg.is_empty() {
    return None;
  }
  if let Some((_, value)) = table.iter().find(|(name, _)| *name == arg) {
    return Some(*value);
  }
  let mut matches = table.iter().filter(|(name, _)| name.starts_with(&arg));
  match (matches.next(), matches.next()) {
    (Some((_, value)), None) => Some(*value),
    _ => None,
  }
}

/// `1:30`, `90`, `90s`, `2m`, `500ms`; a leading `+`/`-` makes it relative.
fn parse_seek(arg: &str) -> Option<Command> {
  let (sign, rest) = match arg.strip_prefix('+') {
    Some(rest) => (Some(1), rest),
    None => match arg.strip_prefix('-') {
      Some(rest) => (Some(-1), rest),
      None => (None, arg),
    },
  };
  let ms = parse_duration_ms(rest.trim())?;
  Some(match sign {
    Some(sign) => Command::SeekBy(sign * ms as i64),
    None => Command::Apply(Box::new(Action::SeekTo(u32::try_from(ms).ok()?))),
  })
}

fn parse_duration_ms(text: &str) -> Option<u64> {
  if text.is_empty() {
    return None;
  }
  if let Some((minutes, seconds)) = text.split_once(':') {
    let minutes: u64 = minutes.parse().ok()?;
    let seconds: u64 = seconds.parse().ok()?;
    return (seconds < 60).then_some((minutes * 60 + seconds) * 1000);
  }
  let (number, unit) = text.split_at(
    text
      .find(|c: char| !c.is_ascii_digit())
      .unwrap_or(text.len()),
  );
  let number: u64 = number.parse().ok()?;
  let ms = match unit {
    "" | "s" | "sec" => number * 1000,
    "ms" => number,
    "m" | "min" => number * 60_000,
    _ => return None,
  };
  (ms <= 24 * 3_600_000).then_some(ms)
}

fn parse_volume(arg: &str) -> Option<Command> {
  if let Some(step) = arg.strip_prefix('+') {
    return step
      .parse::<u8>()
      .ok()
      .map(|step| Command::VolumeBy(i16::from(step)));
  }
  if let Some(step) = arg.strip_prefix('-') {
    return step
      .parse::<u8>()
      .ok()
      .map(|step| Command::VolumeBy(-i16::from(step)));
  }
  arg
    .trim_end_matches('%')
    .parse::<u8>()
    .ok()
    .filter(|volume| *volume <= 100)
    .map(|volume| Command::Apply(Box::new(Action::SetVolume(volume))))
}

/// Tab completion: the verb, or the argument of `focus`, `source`, `repeat`,
/// `shuffle` or `device`. `devices` are the known device names. Returns the
/// completed line, or the line unchanged when the prefix is ambiguous.
#[cfg_attr(not(feature = "tui"), allow(dead_code))]
pub fn complete_command(input: &str, devices: &[String]) -> String {
  let text = input.trim_start_matches(':');
  let Some((verb, arg)) = text.split_once(' ') else {
    let candidates: Vec<&str> = COMMANDS.iter().map(|(name, _)| *name).collect();
    return complete_word(text, &candidates)
      .map_or_else(|| input.to_string(), |verb| format!("{verb} "));
  };
  let candidates: Vec<&str> = match verb.to_lowercase().as_str() {
    "focus" | "goto" => FOCUS_TARGETS.iter().map(|(name, _)| *name).collect(),
    "source" => SOURCES.iter().map(|(name, _)| *name).collect(),
    "repeat" | "loop" => vec!["off", "context", "track"],
    "sort" => SORT_FIELDS.iter().map(|(name, _)| *name).collect(),
    "theme" => crate::core::theme::ThemePreset::all()
      .iter()
      .map(|preset| preset.name())
      .collect(),
    "shuffle" => vec!["on", "off"],
    "device" => devices.iter().map(String::as_str).collect(),
    _ => return input.to_string(),
  };
  complete_word(arg, &candidates).map_or_else(|| input.to_string(), |arg| format!("{verb} {arg}"))
}

/// The longest common completion of `prefix` among `candidates`, when it adds anything.
#[cfg_attr(not(feature = "tui"), allow(dead_code))]
fn complete_word(prefix: &str, candidates: &[&str]) -> Option<String> {
  let lower = prefix.to_lowercase();
  let matches: Vec<&str> = candidates
    .iter()
    .copied()
    .filter(|candidate| candidate.to_lowercase().starts_with(&lower))
    .collect();
  let first = *matches.first()?;
  if matches.len() == 1 {
    return Some(first.to_string());
  }
  let common = matches
    .iter()
    .skip(1)
    .fold(first.to_string(), |common, candidate| {
      common
        .chars()
        .zip(candidate.chars())
        .take_while(|(a, b)| a.eq_ignore_ascii_case(b))
        .map(|(a, _)| a)
        .collect()
    });
  (common.chars().count() > prefix.chars().count()).then_some(common)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn plain_verbs_and_aliases_map_to_actions() {
    assert_eq!(
      parse_command(":play"),
      Ok(Command::Apply(Box::new(Action::Play)))
    );
    assert_eq!(
      parse_command("pp"),
      Ok(Command::Apply(Box::new(Action::TogglePlayback)))
    );
    assert_eq!(
      parse_command(" PREV "),
      Ok(Command::Apply(Box::new(Action::PreviousTrack)))
    );
    assert_eq!(parse_command("q"), Ok(Command::Quit));
    assert!(parse_command("play now").is_err());
    assert_eq!(
      parse_command("dance"),
      Err("Unknown command: dance".to_string())
    );
  }

  #[test]
  fn seek_reads_absolute_and_relative_times() {
    assert_eq!(
      parse_command("seek 1:30"),
      Ok(Command::Apply(Box::new(Action::SeekTo(90_000))))
    );
    assert_eq!(
      parse_command("seek 45"),
      Ok(Command::Apply(Box::new(Action::SeekTo(45_000))))
    );
    assert_eq!(parse_command("seek +10"), Ok(Command::SeekBy(10_000)));
    assert_eq!(parse_command("seek -5s"), Ok(Command::SeekBy(-5_000)));
    assert_eq!(parse_command("seek +2m"), Ok(Command::SeekBy(120_000)));
    assert_eq!(
      parse_command("seek 250ms"),
      Ok(Command::Apply(Box::new(Action::SeekTo(250))))
    );
    for bad in ["seek", "seek 1:75", "seek ten", "seek 5h", "seek 99999m"] {
      assert!(parse_command(bad).is_err(), "{bad}");
    }
  }

  #[test]
  fn volume_takes_an_absolute_value_or_a_step() {
    assert_eq!(
      parse_command("vol 40%"),
      Ok(Command::Apply(Box::new(Action::SetVolume(40))))
    );
    assert_eq!(parse_command("volume +5"), Ok(Command::VolumeBy(5)));
    assert_eq!(parse_command("volume -15"), Ok(Command::VolumeBy(-15)));
    assert!(parse_command("volume 101").is_err());
  }

  #[test]
  fn modes_sleep_focus_and_source_take_their_arguments() {
    assert_eq!(
      parse_command("shuffle on"),
      Ok(Command::Apply(Box::new(Action::SetShuffle(true))))
    );
    assert_eq!(
      parse_command("shuffle"),
      Ok(Command::Apply(Box::new(Action::ToggleShuffle)))
    );
    assert_eq!(
      parse_command("loop one"),
      Ok(Command::Apply(Box::new(Action::SetRepeat(
        RepeatSetting::Track
      ))))
    );
    assert_eq!(
      parse_command("sleep 20"),
      Ok(Command::Apply(Box::new(Action::SetSleepTimer(Some(20)))))
    );
    assert_eq!(
      parse_command("sleep off"),
      Ok(Command::Apply(Box::new(Action::SetSleepTimer(None))))
    );
    assert_eq!(
      parse_command("focus lyr"),
      Ok(Command::Apply(Box::new(Action::Navigate(
        NavTarget::Lyrics
      ))))
    );
    assert_eq!(
      parse_command("source you"),
      Ok(Command::Apply(Box::new(Action::SelectSource(
        Source::YouTube
      ))))
    );
    assert!(
      parse_command("source s").is_err(),
      "spotify and subsonic are ambiguous"
    );
    assert_eq!(
      parse_command("search daft punk"),
      Ok(Command::Search("daft punk".into()))
    );
    assert!(parse_command("search").is_err());
    assert_eq!(
      parse_command("savequeue Road trip"),
      Ok(Command::SaveQueue("Road trip".into()))
    );
    assert!(parse_command("savequeue").is_err());
    assert_eq!(
      parse_command("sort art"),
      Ok(Command::Sort(crate::core::sort::SortField::Artist))
    );
    assert!(
      parse_command("sort a").is_err(),
      "added/artist/album is ambiguous"
    );
    assert_eq!(
      parse_command("theme nord"),
      Ok(Command::Theme("nord".into()))
    );
  }

  #[test]
  fn tab_completes_verbs_and_arguments() {
    assert_eq!(complete_command("sl", &[]), "sleep ");
    assert_eq!(complete_command(":pre", &[]), "previous ");
    assert_eq!(
      complete_command("s", &[]),
      "s",
      "seek/shuffle/stop/… is ambiguous"
    );
    assert_eq!(complete_command("sh", &[]), "shuffle ");
    assert_eq!(complete_command("focus q", &[]), "focus queue");
    assert_eq!(complete_command("source su", &[]), "source subsonic");
    let devices = vec!["Kitchen Speaker".to_string(), "Kitchen TV".to_string()];
    assert_eq!(complete_command("device kit", &devices), "device Kitchen ");
  }
}
