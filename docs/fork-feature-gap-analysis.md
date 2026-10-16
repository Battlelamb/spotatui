# Fork feature gap analysis: spotatui vs. the official Spotify client

**This is a research deliverable.** The ranked top 3 were then implemented, each on its
own branch — see [Implemented](#implemented-top-3-small-wins) at the bottom. Everything
else here is a finding, not code.

## Method

Different method from [fork-feature-shortlist.md](fork-feature-shortlist.md) (round 1,
which mined upstream GitHub issues/discussions). This round instead **read the current
fork source directly** — `src/infra/spotify/router.rs` (every Web-API-shaped path the
internal API answers), `src/cli/` (every subcommand), `src/tui/ui/` + `src/tui/handlers/`
(every screen and keybinding) — and compared it against what the official Spotify client
(desktop/mobile/web) offers, category by category, using the categories the issue named
plus what the source review turned up along the way. Every claim below is checked against
current `main` (commit `a9c306e`), not against an issue filed months ago. Where a category
overlaps round 1's findings, I say so instead of re-deriving it.

## Already implemented — verified, not a gap

The issue named several example categories to check. Most turned out to already be done,
some more completely than the official client itself:

| Category | Verdict | Evidence |
|---|---|---|
| Saved shows / podcast library | **Done.** | `Route::SavedShows` (`GET me/shows`), `RouteId::Podcasts`/`PodcastEpisodes` screens. Round 1's item 5 (resume points / mark-as-played) is the real remaining gap here, already documented. |
| Add to playlist from the playbar | **Done.** | `keymap.rs:274-283`: `w` on the Playbar block, plus a **global** `Shift+W` quick-add, both calling `begin_add_track_to_playlist_flow` on the currently-playing track — not just the track-table `w`. |
| Spotify Connect device handoff | **Done.** | `RouteId::SelectedDevice`, `select_device.rs::transfer_to_selected_device`, `Route::Transfer` (`PUT me/player`). |
| Queue editing/reorder | **Done, and ahead of the official API.** | `core/app/queue.rs`: `move_queue_item` (arbitrary reposition), `remove_queue_item`, plus `Shift+J`/`Shift+K` reorder in `tui/handlers/queue_menu.rs`. The Spotify Web API itself has no reorder/remove-from-queue endpoint at all — this only works because spotatui's native queue is client-owned during native streaming. |
| Recently played | **Done.** | `RouteId::RecentlyPlayed`, `Route::RecentlyPlayed`, and it already has a sort menu (`SortContext::RecentlyPlayed`, fully wired: settings row, keymap, sort popup). |
| Artist/song radio | **Done** (album radio is a smaller remaining gap, see below). | `r` key seeds `IoEvent::GetRecommendationsForSeed` from an artist (`artist.rs`) or a track (`album_tracks.rs`); `RecommendationsContext::{Artist,Song}`. |
| Lyrics | **Done, fully time-synced.** | `infra/spotify/lyrics.rs` parses `LINE_SYNCED` timing; `tui/ui/lyrics.rs` does eased auto-scroll keyed to playback position, with a manual browse mode. Nothing missing here. |
| Follow/unfollow artist | **Done.** | `Action::FollowArtist`/`UnfollowArtist`, even exposed as an AI DJ tool call. |
| Unfollow/delete a playlist | **Done.** | `Action::DeletePlaylist` → `user_unfollow_playlist`. |
| Private session toggle | Already on round 1's shortlist (item 4) — not re-listed here. | |
| Playlist pin/sort (sidebar) | Already on round 1's shortlist (item 2) — not re-listed here. | |

## Genuine gaps, ranked

| # | Feature | Value | Effort | Risk | Picked for round 2? |
|---|---|---|---|---|---|
| 1 | Sleep timer | High | Low | Low | **Yes** |
| 2 | Edit an existing playlist's name/description | High | Low–Med | Low | **Yes** |
| 3 | "Play Next" (insert after current) vs. "Add to Queue" (append) | Med–High | Low | Low | **Yes** |
| 4 | Liked Songs: in-list sort (by title/artist/album/date added) | Med–High | Medium | Low | No — see below |
| 5 | New Releases / new-album browse | High | Unbounded | Med–High | No — see below |
| 6 | Album radio from the album list (not just inside an opened album) | Low | Low | Low | No — minor |
| 7 | Playlist public/private + collaborative toggle | Medium | Low–Med | Low | No — bundle with #2 later |

---

### 1. Sleep timer

**Gap:** nothing in the source matches `sleep.?timer` (checked every directory). The
official Spotify client has shipped a native sleep timer (Settings → Playback → Sleep
Timer) for years — pick a duration, playback pauses when it elapses. spotatui has no
equivalent; the closest thing today is manually pausing before falling asleep.

**Why it's small:** it is entirely local and frontend-neutral — no Spotify API call, no
login, no new dependency. `core/driver/mod.rs::Driver::tick(&mut self, app: &mut App,
elapsed: Duration, env: TickEnv)` already runs every frame with an `elapsed: Duration`;
a countdown is a straight subtraction with no new timing primitive. Pausing reuses
whatever the existing transport-pause path already does.

**Design sketch:**
- A new `App` field (not `view` — per `AGENTS.md`'s rule, "a pending operation... stays
  on `App`", and the GUI would want this too): `sleep_timer: Option<Duration>` (remaining
  time), decremented in `Driver::tick`.
- `Action::SetSleepTimer(Option<Duration>)` (`None` cancels), applied in
  `core/action/apply.rs`.
- When the remaining time reaches zero in `tick`: dispatch the same pause path the
  global transport key uses, clear the field, and `set_status_message("Sleep timer
  elapsed — paused", ...)`.
- Runtime-only, never persisted to `config.yml`/`state.yml` — same explicit choice round
  1 made for the private-session toggle (a restart always starts with no timer running).
- A keybinding to set/extend/cancel it (e.g. cycle 15/30/45/60 min, then off) plus a
  playbar display of the remaining time, following the existing playbar segment pattern.

**Affected modules:** `core/app/` (new field + methods), `core/action/{mod.rs,apply.rs}`,
`core/driver/mod.rs` (tick check), `tui/handlers/mod.rs` (global key), `tui/ui/player.rs`
(playbar display), `tui/keymap.rs` (help row).

---

### 2. Edit an existing playlist's name/description

**Gap:** `Route` in `router.rs` has no `PUT`/`PATCH` arm for `playlists/{id}` — only `GET`
(read), item add/remove, and creation. Once a playlist exists, spotatui cannot rename it
or change its description; the only way is to leave the app and use Spotify's own client.
This is the missing **Update** in an otherwise-complete playlist CRUD surface (Create ✅,
Read ✅, item Add/Remove ✅, Delete/unfollow ✅ via `Action::DeletePlaylist`).

**Why it's small:** the exact primitive already exists and is proven — playlist
*creation* (`playlists::create`) already calls `rename_op(Some(name), description)` +
`list_changes(session, NEW_PLAYLIST_REVISION, ops)` + `post_changes(session, &id,
&changes)` to set the name at creation time. `playlists::playlist()` (the `GET
playlists/{id}` handler) already fetches and exposes `content.revision()` via
`fetch_playlist`. Updating an *existing* playlist is the same three calls with the
playlist's current revision instead of the fixed `NEW_PLAYLIST_REVISION` constant — no
new wire protocol to learn, no internal-API discovery needed.

**Design sketch:**
- `Route::UpdatePlaylistDetails(String)` for `PUT playlists/{id}`, calling a new
  `playlists::update_details(session, id, body)` that fetches the current revision then
  reuses `rename_op` + `list_changes` + `post_changes`.
- A new `Action::EditPlaylistDetails { id, name, description }` and a dialog, modeled on
  `create_playlist.rs`'s existing name-entry stage (a new, smaller `DialogContext` rather
  than overloading `CreatePlaylistStage`, since this edits in place instead of staging a
  multi-step creation flow).
- Scope note, deliberately **not** in this slice: public/private and collaborative flags
  (a different rootlist operation, `add_to_rootlist`'s `public` parameter, not
  `rename_op`) — listed as gap #7, a natural follow-up once this lands.

**Affected modules:** `infra/spotify/{router.rs,playlists.rs}`, `core/action/{mod.rs,apply.rs}`,
`core/app/` (dialog state), `tui/ui/` (edit dialog, modeled on `create_playlist.rs`),
`tui/handlers/` (open the dialog from the playlist sidebar/screen), `tui/keymap.rs`.

---

### 3. "Play Next" vs. "Add to Queue"

**Gap:** the official client has had two distinct context-menu actions for years — "Add
to Queue" (append to the end) and "Play Next" (insert immediately after the current
track) — because on a long queue those are very different user intents. spotatui's
`core/app/queue.rs::add_track_to_native_queue` only ever appends
(`self.native_queue.push(track)`); there is no insert-after-current action anywhere in
the source (`grep -rn "play_next\|PlayNext"` finds nothing but the unrelated
`move_queue_item`/`insert` reorder code).

**Why it's small:** `native_queue` is a plain `Vec<TrackInfo>` representing *only* the
upcoming tracks (the currently-playing track is tracked separately, in
`queue_now_track`/`queue_now_display`), and `move_queue_item` already proves
`self.native_queue.insert(idx, item)` is the right primitive — "play next" is simply
inserting at index `0` instead of pushing to the end. All the existing guard logic in
`add_track_to_native_queue` (Apple Music check, missing-URI check, radio-stream check,
external-Connect-device fallback) carries over unchanged.

**Design sketch:**
- A sibling method, e.g. `add_track_to_native_queue_next`, sharing the same guards and
  inserting at `0` instead of calling `.push`.
- **Honest limitation, stated in the PR, not hidden:** when a Spotify track is routed to
  the Web-API queue fallback (external Connect device active), there is no equivalent —
  `/me/player/queue` only supports append, same as the official Spotify Web API itself.
  "Play Next" on an external device falls back to the existing append behavior with a
  status message explaining why, rather than silently pretending to reorder a queue it
  cannot touch.
- A new `Action::QueueTrackNext` (parallel to the existing add-to-queue action) and a key
  binding alongside the existing "add to queue" key in the track-table handlers that
  already expose it.

**Affected modules:** `core/app/queue.rs`, `core/action/{mod.rs,apply.rs}`, `tui/handlers/`
(wherever "add to queue" is already bound — same call sites, one more key), `tui/keymap.rs`.

---

### 4. Liked Songs: in-list sort — real gap, but Medium, not Small

There is already a complete, reusable sort framework (`core/sort.rs::SortContext`:
`PlaylistTracks`, `SavedAlbums`, `SavedArtists`, `RecentlyPlayed` — each with its own
`SortField` set, a persisted `behavior.default_sort_*` config field, a settings-menu row,
a `,`-key sort popup, and an `apply_sort_field`/`sort_state` match arm) — but **no
`SavedTracks` variant**. The official client lets you sort Liked Songs by title, artist,
album, or date added; spotatui's Liked Songs table has no sort at all, only the server's
default order.

This looked small at first glance (round 1's item 2 priced a conceptually similar
sidebar-sort feature as "Low" effort) — but tracing the *existing* pattern for
`SavedAlbums` end to end surfaces roughly ten touch points: `core/sort.rs` (enum variant +
`available_fields` + a parse test), `core/app/library.rs` (a `sort_saved_tracks` fn +
three match arms), `core/user_config.rs` (`load_sort_default` call), a new persisted
`behavior.default_sort_saved_tracks` field, `core/app/settings_schema.rs` +
`settings_apply.rs` (the settings row — itself "core" under the current UI/UX fence),
`core/app/construction.rs` (default wiring), `tui/keymap.rs` (two rows), `tui/ui/popups.rs`
(the sort-menu title), and the `,`-key wire-up in the saved-tracks track-table handler.
That is a full vertical slice through the existing sort framework, not a bounded
one-file-or-two change — hence Medium, not a round-2 pick. Shuffle itself already works
on Liked Songs today (the global shuffle toggle applies to whatever context is playing),
so only the *sort* half is actually missing.

### 5. New Releases / new-album browse — real gap, but not safely bounded

The official client prominently surfaces new albums (Home, and a dedicated browse
section). spotatui has **no route for this at all** — confirmed directly by the router's
own test, which uses `browse/new-releases` as its literal example of a path that returns
`501 Not Implemented`. The existing `made_for_you` (`infra/spotify/browse.rs`) shows the
*shape* such a feature would take: a Pathfinder persisted-GraphQL query
(`pathfinder_query("browsePage", HASH, variables)`) against a specific `spotify:page:...`
URI. But finding the *correct* page URI and persisted-query hash for New Releases means
observing the official client's own traffic — exactly the kind of internal-API discovery
round 1 flagged as the blocker for podcast resume points (item 5), and this task's own
constraints forbid logging into Spotify or running the app against real account data. One
bounded alternative exists with zero new discovery — compose it entirely from routes that
already work: fetch followed artists (`FollowedArtists`, already implemented) and fan out
`artist_albums` (already implemented) per artist, merge-sorted by release date. That
avoids the unknown-endpoint risk, but a many-artist fan-out plus a new screen and
pagination is its own non-trivial feature, not a small win. **Recommendation: a spike
first** (same shape as round 1's item 5 spike), not an implementation slice, for either
approach.

### 6. Album radio from the album list — minor, not worth a slot

`album_list.rs` (the outer list of saved albums / an artist's discography) has no `r`
binding, while `artist.rs` and `album_tracks.rs` (inside an opened album) both do. In
practice this is already reachable in two keystrokes (open the album, select any track,
press `r` — which already seeds `RecommendationsContext::Song`), since the official
Spotify Web API has never supported `seed_albums` either, the real underlying action is
"song radio from one of this album's tracks" either way. Worth a one-line follow-up, not
a standalone round-2 slot.

### 7. Playlist public/private + collaborative toggle — bundle with #2 later

Round 1's item 4 (private *session*) is about hiding *plays* from your taste profile —
unrelated to this: a playlist's own `public`/`collaborative` flags, which the official
client exposes right next to the name/description in the same "Edit Details" sheet. The
`add_to_rootlist(session, &uri, Some(public))` call already used at creation suggests the
primitive exists; natural scope is as a follow-up PR once #2 (name/description editing)
lands, not bundled into the same PR per the "one concern per branch" rule.

---

## Sources

- Current fork `main` (commit `a9c306e`), read directly: `src/infra/spotify/router.rs`
  (every `Route` arm), `src/infra/spotify/{playlists,library,player,browse,lyrics}.rs`,
  `src/core/app/{queue,discover,library}.rs`, `src/core/sort.rs`, `src/tui/handlers/`,
  `src/tui/ui/`, `src/tui/keymap.rs`, `docs/cli.md`.
- [fork-feature-shortlist.md](fork-feature-shortlist.md) (round 1), read in full to avoid
  re-deriving overlapping categories (playlist sidebar sort/pin, private session, podcast
  resume points, Listening Party).
- Official Spotify client feature set as of 2026-10-16, from general knowledge of its
  current desktop/mobile UI (sleep timer, Play Next vs. Add to Queue, playlist Edit
  Details sheet, New Releases section, Liked Songs sort) — no Spotify account was used
  and no network request was made against Spotify to produce this comparison.

## Implemented: top 3 small wins

Each landed on its own local branch, in its own worktree, per the board's local-only-hold
and one-concern-per-branch rules. Branch names, commit SHAs, diffs, and test output are in
the Paperclip issue comment (SPO-19), not duplicated here since this file is meant to
outlive any one run:

1. Sleep timer
2. Edit an existing playlist's name/description
3. "Play Next" vs. "Add to Queue"
