//! The status and control socket (ncspot's IPC): a Unix socket in a private
//! directory. A client reads one JSON status line on connect and one per
//! change, and may write command lines (the `:` command syntax); each gets a
//! one-line JSON reply.

use crate::core::app::App;
use crate::core::command::{parse_command, Command};
use crate::infra::media_metadata::{current_playback_snapshot, PlaybackSnapshot};
use anyhow::{Context, Result};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::Mutex;

/// How often a connection checks for a status change.
const STATUS_POLL: Duration = Duration::from_millis(500);
/// The longest command line read; longer input closes the connection.
const MAX_LINE: usize = 4096;

/// `$XDG_RUNTIME_DIR/spotatui/spotatui.sock`, else the state directory.
pub fn socket_path() -> Option<PathBuf> {
  let runtime = std::env::var_os("XDG_RUNTIME_DIR")
    .map(PathBuf::from)
    .filter(|dir| dir.is_absolute() && !cfg!(test));
  match runtime {
    Some(dir) => Some(dir.join("spotatui").join("spotatui.sock")),
    None => crate::core::paths::app_state_dir().map(|dir| dir.join("spotatui.sock")),
  }
}

/// The status line clients read: the playing item, position, volume and modes.
pub fn status_json(snapshot: Option<&PlaybackSnapshot>, volume: u32) -> Value {
  match snapshot {
    Some(snapshot) => json!({
      "state": if snapshot.is_playing { "playing" } else { "paused" },
      "title": snapshot.metadata.title,
      // Some catalog credits carry stray whitespace (a trailing tab).
      "artists": snapshot.metadata.artists.iter().map(|artist| artist.trim()).collect::<Vec<_>>(),
      "album": snapshot.metadata.album,
      "uri": snapshot.item_uri,
      "duration_ms": snapshot.metadata.duration_ms,
      "progress_ms": snapshot.progress_ms as u64,
      "volume": volume,
      "shuffle": snapshot.shuffle,
      "repeat": snapshot.repeat.map(|repeat| format!("{repeat:?}").to_lowercase()),
      "live": snapshot.is_live,
    }),
    None => json!({ "state": "stopped", "volume": volume }),
  }
}

/// The status without the position, to tell a real change from the clock.
fn status_key(status: &Value) -> Value {
  let mut key = status.clone();
  if let Some(map) = key.as_object_mut() {
    map.remove("progress_ms");
  }
  key
}

async fn current_status(app: &Arc<Mutex<App>>) -> Value {
  let app = app.lock().await;
  status_json(
    current_playback_snapshot(&app).as_ref(),
    app.desired_volume(),
  )
}

/// Run one command line. Leaving, the help screen and the logout stay with
/// the person at the keyboard.
async fn run_line(app: &Arc<Mutex<App>>, line: &str) -> Value {
  let line = line.trim();
  if line == "status" {
    return current_status(app).await;
  }
  match parse_command(line) {
    Err(error) => json!({ "ok": false, "error": error }),
    Ok(Command::Quit | Command::Help | Command::Logout | Command::Logs) => {
      json!({ "ok": false, "error": "not available over the socket" })
    }
    Ok(Command::Search(text)) => {
      let mut app = app.lock().await;
      app.apply(crate::core::action::Action::SearchActiveSource(text));
      json!({ "ok": true })
    }
    Ok(_) => {
      let mut app = app.lock().await;
      app.run_command(line);
      json!({ "ok": true, "message": app.status_message() })
    }
  }
}

/// Take every complete line out of `pending`. A partial line longer than
/// [`MAX_LINE`] is an error, which closes the connection.
fn take_lines(pending: &mut Vec<u8>) -> Result<Vec<String>> {
  let mut lines = Vec::new();
  while let Some(end) = pending.iter().position(|byte| *byte == b'\n') {
    let line: Vec<u8> = pending.drain(..=end).collect();
    anyhow::ensure!(
      line.len() <= MAX_LINE + 1,
      "line longer than {MAX_LINE} bytes"
    );
    lines.push(String::from_utf8_lossy(&line).trim().to_string());
  }
  anyhow::ensure!(
    pending.len() <= MAX_LINE,
    "line longer than {MAX_LINE} bytes"
  );
  Ok(lines)
}

async fn serve(app: Arc<Mutex<App>>, stream: UnixStream) -> Result<()> {
  use tokio::io::AsyncReadExt;
  let (mut reader, mut writer) = stream.into_split();
  let mut pending = Vec::new();
  let mut chunk = [0u8; 1024];
  let mut last = current_status(&app).await;
  writer.write_all(format!("{last}\n").as_bytes()).await?;
  let mut poll = tokio::time::interval(STATUS_POLL);
  loop {
    tokio::select! {
      // `read` is cancel-safe: a status tick between two chunks loses nothing.
      read = reader.read(&mut chunk) => {
        let read = read?;
        if read == 0 {
          return Ok(());
        }
        pending.extend_from_slice(&chunk[..read]);
        for line in take_lines(&mut pending)? {
          if line.is_empty() {
            continue;
          }
          let reply = run_line(&app, &line).await;
          writer.write_all(format!("{reply}\n").as_bytes()).await?;
        }
      }
      _ = poll.tick() => {
        let status = current_status(&app).await;
        if status_key(&status) != status_key(&last) {
          writer.write_all(format!("{status}\n").as_bytes()).await?;
          last = status;
        }
      }
    }
  }
}

/// Bind the socket and serve it in the background. The single-instance lock
/// makes a leftover socket file stale, so it is replaced.
pub fn spawn(app: Arc<Mutex<App>>) -> Result<PathBuf> {
  let path = socket_path().context("no runtime or state directory")?;
  let dir = path.parent().context("socket path has no parent")?;
  crate::core::paths::ensure_private_dir(dir)?;
  match std::fs::remove_file(&path) {
    Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
      return Err(error).with_context(|| format!("removing {}", path.display()));
    }
    _ => {}
  }
  let listener =
    UnixListener::bind(&path).with_context(|| format!("binding {}", path.display()))?;
  {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
  }
  tokio::spawn(async move {
    loop {
      match listener.accept().await {
        Ok((stream, _)) => {
          let app = Arc::clone(&app);
          tokio::spawn(async move {
            if let Err(error) = serve(app, stream).await {
              log::debug!("ipc: connection closed: {error}");
            }
          });
        }
        Err(error) => {
          log::warn!("ipc: accept failed: {error}");
          tokio::time::sleep(Duration::from_secs(1)).await;
        }
      }
    }
  });
  Ok(path)
}

/// Remove the socket file on exit, so a client sees no listener instead of a refusal.
pub fn remove_socket() {
  if let Some(path) = socket_path() {
    let _ = std::fs::remove_file(path);
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::infra::media_metadata::{PlaybackItemKind, PlaybackMetadata, PlaybackSource};

  #[test]
  fn nothing_playing_reads_as_stopped() {
    assert_eq!(
      status_json(None, 40),
      json!({ "state": "stopped", "volume": 40 })
    );
  }

  #[test]
  fn a_position_change_alone_is_not_a_status_change() {
    let snapshot = PlaybackSnapshot {
      metadata: PlaybackMetadata {
        title: "Song".into(),
        artists: vec!["A".into()],
        album: "Album".into(),
        image_url: None,
        duration_ms: 1000,
      },
      item_kind: PlaybackItemKind::Track,
      item_id: None,
      item_uri: Some("spotify:track:x".into()),
      context_uri: None,
      source: PlaybackSource::NativeContext,
      progress_ms: 10,
      is_playing: true,
      is_live: false,
      shuffle: false,
      repeat: None,
    };
    let before = status_json(Some(&snapshot), 50);
    let mut later = snapshot.clone();
    later.progress_ms = 900;
    assert_eq!(
      status_key(&before),
      status_key(&status_json(Some(&later), 50))
    );
    later.is_playing = false;
    assert_ne!(
      status_key(&before),
      status_key(&status_json(Some(&later), 50))
    );
    assert_eq!(before["state"], "playing");
    assert_eq!(before["uri"], "spotify:track:x");
    let mut tabbed = snapshot.clone();
    tabbed.metadata.artists = vec!["Corrosion Of Conformity\t".into()];
    assert_eq!(
      status_json(Some(&tabbed), 50)["artists"][0],
      "Corrosion Of Conformity"
    );
  }

  #[tokio::test]
  async fn the_socket_refuses_commands_that_belong_to_the_keyboard() {
    let app = Arc::new(Mutex::new(App::default()));
    for line in ["quit", "help", "logout", "logs"] {
      let reply = run_line(&app, line).await;
      assert_eq!(reply["ok"], false, "{line}");
    }
    assert_eq!(run_line(&app, "dance").await["ok"], false);
    assert_eq!(run_line(&app, "status").await["state"], "stopped");
    assert_eq!(run_line(&app, "sleep 10").await["ok"], true);
    assert!(app.lock().await.sleep_timer_remaining().is_some());
  }

  #[test]
  fn lines_split_on_newlines_and_a_runaway_line_fails() {
    let mut pending = b"play\nseek +10\nvol".to_vec();
    assert_eq!(take_lines(&mut pending).unwrap(), ["play", "seek +10"]);
    assert_eq!(pending, b"vol");
    pending.extend(std::iter::repeat_n(b'x', MAX_LINE));
    assert!(take_lines(&mut pending).is_err());
  }
}
