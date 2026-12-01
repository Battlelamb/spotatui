# Keybindings

Press `?` in spotatui to see the help menu with all keybindings. Inside the
help menu, press the search key (`/` by default) to filter rows by key,
description, or context; matching text is highlighted in the visible rows.
Press `Enter` to apply the filter and `Esc` to clear it.

The menu lists what the active source and your Spotify session can do. A
rebindable key that needs more stays listed with a suffix such as
`(needs Spotify)` or `(not for Local Files)`; a fixed key of a screen the
source cannot reach is left out until you switch source or log in.

The same search key filters the Settings screen, so you can jump to a setting
instead of scrolling for it. The query is fuzzy: its characters only have to
appear in order, so `volinc` finds **Volume Increment** and `skms` finds
**Seek Duration (ms)**. Rows are matched on their name and on their
`config.yml` key, and ranked best-first with the matched characters
highlighted. The filter applies to the tab you are on and survives `←`/`→`, so
one query can be walked across tabs.

## Default Keybindings

Every rebindable action has one row below, with its `keybindings:` config
key and its default from `UserConfig::new`. The five AI DJ keys live in the
[AI DJ keys](#ai-dj-keys) table further down.

| Action | Default | Config key |
|---|---|---|
| Go back / Quit | `q` | `back` |
| Navigate up (vim-style) | `k` | `move_up` |
| Navigate down (vim-style) | `j` | `move_down` |
| Navigate left (vim-style) | `h` | `move_left` |
| Navigate right (vim-style) | `l` | `move_right` |
| Next page | `Ctrl-d` | `next_page` |
| Previous page | `Ctrl-u` | `previous_page` |
| Jump to start of list | `Ctrl-a` | `jump_to_start` |
| Jump to end of list | `Ctrl-e` | `jump_to_end` |
| Jump to album | `a` | `jump_to_album` |
| Jump to artist's albums | `A` | `jump_to_artist_album` |
| Jump to context | `o` | `jump_to_context` |
| Switch music source / select playback device | `d` | `manage_devices` |
| Volume down | `-` | `decrease_volume` |
| Volume up | `+` | `increase_volume` |
| Toggle play/pause | `Space` | `toggle_playback` |
| Seek backward | `<` | `seek_backwards` |
| Seek forward | `>` | `seek_forwards` |
| Next track | `n` | `next_track` |
| Previous track | `p` | `previous_track` |
| Force previous track (skip position restore) | `P` | `force_previous_track` |
| Show help | `?` | `help` |
| Toggle shuffle | `Ctrl-s` | `shuffle` |
| Toggle repeat mode | `Ctrl-r` | `repeat` |
| Search | `/` | `search` |
| Seek to the selected line in the lyrics view (Enter works there too; elsewhere Enter is fixed) | `Enter` | `submit` |
| Copy song URL | `c` | `copy_song_url` |
| Copy album URL | `C` | `copy_album_url` |
| Audio visualization | `v` | `audio_analysis` |
| Lyrics view (the old name `basic_view` still works) | `B` | `lyrics_view` |
| Toggle miniplayer view | `T` | `miniplayer_view` |
| Cover art view (cover-art builds — every released binary; a plain `cargo run` without the feature ignores it) | `G` | `cover_art_view` |
| Add to queue | `z` | `add_item_to_queue` |
| Show queue | `Q` | `show_queue` |
| Remove from queue | `x` | `remove_from_queue` |
| Open settings (`Ctrl-,` on macOS) | `Alt-,` | `open_settings` |
| Save settings | `Alt-s` | `save_settings` |
| Listening party | `Ctrl-p` | `listening_party` |
| Like / save track | `F` | `like_track` |
| Pin / unpin a Spotify sidebar playlist | `t` | `pin_playlist` |
| Generate recap | `R` | `generate_recap` |
| Play the hovered track next (head of the queue) | `Z` | `play_next` |
| Mute / unmute (restores the volume from before the mute) | `_` | `toggle_mute` |
| Stop (pause and rewind to the start) | `Ctrl-x` | `stop_playback` |
| Cycle the sleep timer: 15, 30, 45, 60, 90 minutes, off | `Alt-t` | `sleep_timer` |
| Move the track list cursor to the playing track | `.` | `jump_to_playing_track` |
| Open the Spotify link or URI in the clipboard | `O` | `open_link_from_clipboard` |
| Open the `:` command line | `:` | `command_prompt` |
| Find in the open list | `\` | `find_in_list` |
| Actions for the hovered track | `i` | `item_actions` |
| Actions for the playing track | `I` | `playing_actions` |

Change the pin key in **Settings → Keybindings → Pin / Unpin Playlist** or with
`keybindings.pin_playlist` in `config.yml`. Settings refuses a key already used
by another listed action. If the config file gives pinning the same key as
navigation or another sidebar action, navigation and the existing action keep
priority: this includes entering a playlist, sorting (`,`), deleting (`D`),
mirroring (`m`), and the `H` / `M` / `L` list jumps. Choose a different pin key
to use both actions.

Like other named actions, `pin_playlist` reserves its configured key against
`plugin_commands`. A plugin command on `t` is skipped with a warning while `t`
is the pin key; rebind either action to avoid the collision.

### Command line

`:` opens a command line in the search box. Tab completes the command and
its argument, Enter runs it, and Esc closes it. Commands:

| Command | Does |
|---|---|
| `play`, `pause`, `toggle` (`pp`), `stop`, `next`, `previous` (`prev`) | Transport |
| `seek 1:30`, `seek 45`, `seek +10`, `seek -5s`, `seek +2m` | Absolute or relative seek |
| `volume 40`, `volume +5`, `volume -10` (`vol`), `mute` | Volume |
| `shuffle [on\|off]`, `repeat [off\|context\|track]` (`loop`) | Modes; no argument toggles or cycles |
| `like` (`save`) | Save or unsave the playing item |
| `queue`, `clear` | Open or clear the queue |
| `savequeue NAME` | Save the playing queue item and the queue as a new Spotify playlist (`S` on the Queue screen) |
| `search TEXT` | Search the active source |
| `open LINK` | Open a Spotify link or URI |
| `sleep 30`, `sleep off`, `sleep` | Set, cancel or cycle the sleep timer |
| `jump`, `album`, `artist`, `context` | Go to the playing track, album, artist or context |
| `focus queue\|lyrics\|devices\|settings\|help\|recent\|party\|visualizer\|mini\|home` (`goto`) | Open a screen |
| `source spotify\|local\|subsonic\|radio\|youtube\|qobuz` | Switch the browse source |
| `device NAME` | Play on the first device whose name starts with NAME |
| `sort name\|added\|artist\|album\|duration\|released\|default` | Sort the focused list (tracks, albums, artists, Recently Played, the playlist sidebar) |
| `theme NAME` | Switch the theme preset (`theme tokyo`, `theme nord`); saved to `config.yml` |
| `newplaylist NAME` | Create an empty Spotify playlist |
| `add` | Add the playing track to a playlist |
| `refresh` | Fetch the playback, the queue and the devices again |
| `logs` | Show the tail of this session's log, errors and warnings colored |
| `reload` | Read `config.yml` again: keys, theme and behavior (streaming settings apply at the next launch) |
| `reconnect` | Rebuild spotatui's own Spotify player in place: after a new audio output, or a stuck session |
| `logout` | Forget the saved Spotify login, then ask to quit; the next launch logs in again |
| `recap`, `help`, `quit` (`q`) | Recap, the key list, leave (asks first) |

### Item actions

`i` opens a menu of everything the hovered track allows: play, play next, add
to queue, add to a playlist, save to Liked Songs, go to the album or each
artist, start a radio, copy the link, and remove it from the queue on the
Queue screen. `I` opens the same menu for the playing track; `i` falls back to
it where no track is hovered. Pick a row with `Enter` or its number, and close
the menu with `Esc` or `i`. Tracks from other sources offer the playback rows
only.

### Counts

Type a number before a move, page, seek, volume, skip or queue-reorder key
to repeat it, as in vim: `5j` moves five rows down, `3n` skips three tracks,
`4>` seeks four steps. The playbar shows the count while you type it; any
other key drops it. Settings, the help menu, the sort menu, the Listening
Party, Friends and plugin screens keep their own digit keys.

### Find in list

`\` opens find over the track list, album, queue or Recently Played you are
in. The cursor jumps to the first row whose title, artists or album hold every
typed word, as you type. `Up`/`Down` (or `Ctrl-p`/`Ctrl-n`) walk the matches,
`Enter` keeps the row, and `Esc` puts the cursor back. Find offers the last
query again, so `\` then `Enter` jumps to the next match.

### Sleep timer

`Alt-t` steps the timer through 15, 30, 45, 60 and 90 minutes, then off. The
playbar shows the time left, and playback pauses when it runs out. The timer
lives only while the app runs: a restart starts without one.

### Now playing panel

`Enter` on the playbar opens a panel to the right of the main content with the
cover (cover-art builds) and the playing track's album, year, track number,
length, device, liked and explicit marks, and the next items in the queue once
the queue has been fetched for this track. `Enter` again closes it. The panel
steps aside while you type a search or read its results, and on a terminal too
narrow to keep the content 60 columns wide; it comes back by itself afterwards.
The playbar leaves out its own cover thumbnail while the panel shows.

### Pane keys

These keys arrange the views you detach beside the main layout. `Alt` with an
arrow key also moves the focus, and `Alt-Shift` with an arrow key swaps panes. See
[Detached panes](configuration.md#detached-panes).

| Action | Default | Config key |
|---|---|---|
| Detach the open full-screen view into a pane, or put the focused pane back to full screen | `Alt-d` | `detach_pane` |
| Close the focused pane, or hide the main layout when it has focus | `Alt-x` | `close_pane` |
| Focus the pane on the left | `Alt-h` | `focus_pane_left` |
| Focus the pane below | `Alt-j` | `focus_pane_down` |
| Focus the pane above | `Alt-k` | `focus_pane_up` |
| Focus the pane on the right | `Alt-l` | `focus_pane_right` |
| Swap the focused pane with the pane on the left | `Alt-H` | `move_pane_left` |
| Swap the focused pane with the pane below | `Alt-J` | `move_pane_down` |
| Swap the focused pane with the pane above | `Alt-K` | `move_pane_up` |
| Swap the focused pane with the pane on the right | `Alt-L` | `move_pane_right` |
| Turn the split of the focused pane | `Alt-r` | `rotate_pane` |
| Make the focused pane larger | `Alt-=` | `grow_pane` |
| Make the focused pane smaller | `Alt--` | `shrink_pane` |
| Close every pane and show the main layout again | `Alt-0` | `reset_panes` |

A few keys in the help menu are fixed and have no config name: the sort menu
(`,`), the visualizer style picker (`V`), list jumps `H` / `M` / `L`, the
layout keys (`{` / `}`, `(` / `)`, `|`), `s` (save the selected track),
`w` (add a track to a playlist), `^` (seek to the start of the track) and
`X` on the Queue screen (clear the whole queue), `S` there (save the queue as
a playlist), and `J` / `K` in a playlist
(move the hovered track down or up). They cannot be rebound from
`config.yml`.

## Customizing Keybindings

Edit `config.yml` in the spotatui app config directory (`$XDG_CONFIG_HOME/spotatui`
when `XDG_CONFIG_HOME` is set to an absolute path, or `~/.config/spotatui` when
it is unset or not absolute):

```yaml
keybindings:
  back: "q"
  jump_to_album: "a"
  toggle_playback: " "
  # ... etc
```

Every row in the tables above is a `keybindings:` entry: the config key names
the action and the value is its new default. Use the tables as the full list of
rebindable names — 50 actions, the 14 pane keys and the five AI DJ keys below.

### Key Format

- Single keys: `"a"`, `"/"`, `" "` (or `"space"`)
- With Ctrl: `"ctrl-q"`, `"ctrl-s"`, `"ctrl--"` (Ctrl and the `-` key)
- With Alt: `"alt-,"`, `"alt-s"`, `"alt--"`, `"alt-H"` for Alt with Shift, and `"alt-left"` or `"alt-shift-left"` for an arrow (left, right, up, down)
- With Shift: use the capital letter, `"A"`, `"C"` (Shift is not a modifier of its own)
- Special keys: `"enter"`, `"tab"`, `"esc"` (or `"escape"`), `"backspace"`,
  `"del"`, `"left"` / `"right"` / `"up"` / `"down"`, `"pageup"` / `"pagedown"`,
  `"home"` / `"end"`, `"ins"` (or `"insert"`), and `"f0"` through `"f12"`

All of these names are case-insensitive, so `"ENTER"` and `"enter"` both work.
A value that is a single character is taken as-is, so `"A"` means Shift+a.

> **Note:** Three-key combinations like `ctrl-alt-q` are not supported.

> **Watch out for `delete` vs `del`:** `"delete"` maps to the **Backspace** key
> and `"del"` maps to the **Delete** key — the opposite of what most people
> expect.

Some keys are reserved and cannot be remapped through Settings: `H`, `M` and
`L` (jump to the top, middle and bottom of a list), `up`, `down`, `left`,
`right`, `backspace` and `enter`. The Settings screen refuses them with an
error, and a `plugin_commands` binding on one of them is skipped with a log
warning. Because `"delete"` counts as Backspace (see the note above), a plugin
command bound to `delete` is skipped too, and the log calls it `backspace`.

If a value cannot be parsed, the binding keeps its default and a warning is
logged at startup. A name that is not one of the config keys in the table
above (or the AI DJ keys below) is silently ignored — unknown names produce no
warning, so check your spelling against the table.

## AI DJ keys

Only present in builds with the `ai-dj` feature. All five are rebindable as
`dj_open`, `dj_toggle_auto_queue`, `dj_vibe_shift`, `dj_toggle_fresh_only`, and
`dj_pick_model`.

| Action | Default | Config key |
|---|---|---|
| Open the AI DJ screen | `Ctrl-j` | `dj_open` |
| Toggle continuous auto-queue | `Ctrl-t` | `dj_toggle_auto_queue` |
| Vibe shift (drop the DJ's queued tail, change direction) | `Ctrl-y` | `dj_vibe_shift` |
| Toggle "only tracks I don't already have" | `Ctrl-o` | `dj_toggle_fresh_only` |
| Choose which AI and model the DJ uses | `Ctrl-g` | `dj_pick_model` |

On the DJ screen itself the prompt takes every printable key, so `j`/`k` type
rather than navigate; scroll the transcript with the arrow and page keys. `Esc`
clears a half-typed prompt, and leaves the screen when the prompt is already empty.

The four action keys other than `dj_open` still work while the prompt has focus,
because they carry a modifier. If you rebind one to a bare character, that character
types instead, since a typing surface has to be able to contain it.

While the AI/model picker is open it is modal and takes every key: `↑`/`↓` (or
`j`/`k`) move, `1`-`9` pick a numbered row, `Enter` chooses, and `Esc` steps back
one step at a time, closing the picker from the first step and keeping whatever
brain you already had. Nothing else reaches the DJ or the rest of the app, so a
keypress cannot start background work with the backend you are mid-way through
replacing.

See [`docs/ai-dj.md`](ai-dj.md).
