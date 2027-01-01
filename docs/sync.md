# Listening history sync (fork feature)

Mystify keeps its listening history and statistics locally, per device.
This fork can sync that history between your devices through a **private
GitHub repository that you own**. Spotify itself offers no API to store
this data in your Spotify account, so the data repository is the storage;
your Spotify account only decides which local history file is synced.

## How it works

- Each device owns one file in the data repository:
  `devices/<device>.jsonl`, one JSON play per line (the same fields
  Mystify stores locally: start time, track URI, title, artists, heard
  time, skipped, …).
- On startup and then every `interval_secs` (default 300), a background
  thread downloads the other devices' files, merges them into the local
  history (deduplicated by start time + track URI, keeping the longest
  heard time), and uploads this device's snapshot if it changed.
- Uploads are skipped when nothing changed. With no network, the cycle
  fails quietly and retries next interval. There is no upload on exit;
  the last plays sync at most one interval later, or on next startup.
- Sync follows the **Remember local listening** toggle: with local
  history off, nothing is downloaded or uploaded.
- Clearing history in Settings publishes a tombstone
  (`devices/<device>.clear.json`): plays at or before the clear time are
  dropped on every device and are not resurrected by later syncs. Plays
  after the clear are kept.
- The token is read only from `sync.json`, sent only to
  `api.github.com`, and never written to the data repository or logged.

## Setup

1. Create a **private** GitHub repository for the data, e.g.
   `mystify-sync`. It can be completely empty.
2. Create a **fine-grained personal access token**
   (GitHub → Settings → Developer settings → Fine-grained tokens):
   - Repository access: only that data repository.
   - Permissions: **Contents: Read and write**. Nothing else.
3. On each device, create `sync.json` in Mystify's data folder
   (`%LOCALAPPDATA%\mystify\` on Windows,
   `~/.local/share/mystify/` on Linux):

   ```json
   {
     "token": "github_pat_…",
     "repo": "your-github-user/mystify-sync",
     "device": "windows",
     "enabled": true,
     "interval_secs": 300
   }
   ```

   Use a different `device` name per machine (`windows`, `ubuntu`, …);
   lowercase letters, digits, `-` and `_` only. An optional `"branch"`
   selects a non-default branch of the data repository.
4. Restart Mystify. `sync.json` is read once, when the account is known
   and local history is enabled.

Keep `sync.json` private: it contains the token. On Linux,
`chmod 600 ~/.local/share/mystify/sync.json` is a good idea.

## Notes and limits

- History only: settings, themes, extensions, sessions and the local
  "for you" taste stats are not synced.
- At most 100,000 plays are kept, same as local history.
- Two devices playing at the same time merge fine; each writes only its
  own file, so there are no write conflicts. A play heard on two devices
  at the exact same millisecond with the same track counts once.
- Sync state (last upload hash, applied tombstone) lives in
  `listening/sync-state-<account>.json` in the data folder. Deleting it
  only causes one redundant upload.
- Errors are printed to stderr as `[mystify-sync] …` and retried next
  cycle; they never block playback or the UI.
