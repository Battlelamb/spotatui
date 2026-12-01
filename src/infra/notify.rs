//! Desktop notifications on a track change, through the platform's own tool:
//! `notify-send` on Linux and the BSDs, `osascript` on macOS. No new crate;
//! a missing tool only fails the spawn, which is logged once.

use crate::infra::media_metadata::PlaybackSnapshot;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

/// The title and body a track change shows.
pub fn notification_text(snapshot: &PlaybackSnapshot) -> (String, String) {
  let title = snapshot.metadata.title.trim().to_string();
  let artists = snapshot
    .metadata
    .artists
    .iter()
    .map(|artist| artist.trim())
    .collect::<Vec<_>>()
    .join(", ");
  let body = match (artists.trim(), snapshot.metadata.album.trim()) {
    ("", "") => String::new(),
    (artists, "") => artists.to_string(),
    ("", album) => album.to_string(),
    (artists, album) => format!("{artists} — {album}"),
  };
  (title, body)
}

/// The command that shows one notification, or `None` on a platform with no
/// tool. Arguments are passed as argv, never through a shell.
fn command(title: &str, body: &str) -> Option<Command> {
  if cfg!(target_os = "macos") {
    // AppleScript string literals: escape the backslash and the quote.
    let quote = |text: &str| text.replace('\\', "\\\\").replace('"', "\\\"");
    let mut command = Command::new("osascript");
    command.arg("-e").arg(format!(
      "display notification \"{}\" with title \"{}\"",
      quote(body),
      quote(title)
    ));
    Some(command)
  } else if cfg!(any(
    target_os = "linux",
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "netbsd"
  )) {
    let mut command = Command::new("notify-send");
    command
      .arg("--app-name=spotatui")
      .arg("--expire-time=5000")
      .arg("--")
      .arg(title)
      .arg(body);
    Some(command)
  } else {
    None
  }
}

/// Show the notification for a new track without blocking the tick: the child
/// is reaped on its own thread.
pub fn track_changed(snapshot: &PlaybackSnapshot) {
  static WARNED: AtomicBool = AtomicBool::new(false);
  let (title, body) = notification_text(snapshot);
  if title.is_empty() {
    return;
  }
  let Some(mut command) = command(&title, &body) else {
    return;
  };
  command
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::null());
  match command.spawn() {
    Ok(mut child) => {
      std::thread::spawn(move || {
        let _ = child.wait();
      });
    }
    Err(error) => {
      if !WARNED.swap(true, Ordering::Relaxed) {
        log::warn!("desktop notification failed: {error}");
      }
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::infra::media_metadata::{PlaybackItemKind, PlaybackMetadata, PlaybackSource};

  fn snapshot(title: &str, artists: &[&str], album: &str) -> PlaybackSnapshot {
    PlaybackSnapshot {
      metadata: PlaybackMetadata {
        title: title.into(),
        artists: artists.iter().map(|artist| artist.to_string()).collect(),
        album: album.into(),
        image_url: None,
        duration_ms: 0,
      },
      item_kind: PlaybackItemKind::Track,
      item_id: None,
      item_uri: None,
      context_uri: None,
      source: PlaybackSource::NativeContext,
      progress_ms: 0,
      is_playing: true,
      is_live: false,
      shuffle: false,
      repeat: None,
    }
  }

  #[test]
  fn the_body_joins_what_is_known() {
    assert_eq!(
      notification_text(&snapshot("Song", &["A", "B"], "Album")),
      ("Song".into(), "A, B — Album".into())
    );
    assert_eq!(
      notification_text(&snapshot("Song", &[], "Album")),
      ("Song".into(), "Album".into())
    );
    assert_eq!(
      notification_text(&snapshot("Song", &["A"], "")),
      ("Song".into(), "A".into())
    );
  }

  #[cfg(target_os = "linux")]
  #[test]
  fn linux_passes_the_text_as_arguments_after_a_separator() {
    let command = command("-rf title", "body").expect("a Linux tool");
    let args: Vec<_> = command
      .get_args()
      .map(|arg| arg.to_string_lossy().into_owned())
      .collect();
    assert_eq!(
      args,
      [
        "--app-name=spotatui",
        "--expire-time=5000",
        "--",
        "-rf title",
        "body"
      ]
    );
  }
}
