# Mystify 0.10.7

## What's new

- Added a **Show lyrics preview in Details tab** toggle under **Settings → Audio → Lyrics** (also enabled by Minimal Mode).
- Fixed song-switch flicker (#247), Spotify profile rate limits (#246), and kept external cover videos playing when unfocused (PR #249).
- Added customizable keybinds (#251), synced lyrics opacity/glow & CSS hooks (#248), and a built-in local `.lrc` lyrics & tap-to-sync editor (#250).
- **Lyrics & UI polish:**
  - **Details tab toggle:** Turn off **Lyrics preview** anytime in **Settings → Audio → Lyrics** to keep the Details tab clean and skip extra lyrics requests.
  - **Synced lyrics styling (#248):** Tune **Inactive line opacity** and **Active line glow** directly in Settings, or theme with `--lyric-active-color`, `--lyric-inactive-color`, `--lyric-inactive-opacity`, `--lyric-glow-color`, and `--lyric-glow-opacity`.
  - **Local lyrics & tap-to-sync editor (#250):** Add, paste, or import `.lrc`/`.txt` lyrics for local tracks, tap `Enter` (or **Stamp time**) while playing to sync each line, nudge by `±0.1s`, and save to `<audio>.lrc` (or Mystify's data folder if read-only).
- **Bug fixes:**
  - **Song switching (#247):** Faster `~20 ms` fade-out when switching directly to another track, no false stopped-state flash during manual crossfade loading, and duplicate-click protection before track-state checks.
  - **Profile rate limits (#246):** Sequential, demand-only profile/follower/following fetches, disk caching for visited user profiles, and shared HTTP 429 cooldown with retry backoff.
  - **External cover videos (PR #249):** Extension cover videos keep playing when Mystify loses window focus while standard Canvas videos retain focus-pause behavior.
- **Customizable keybinds (#251):** Click any shortcut under **Settings → Controls → Keyboard shortcuts** to rebind it, press `Backspace` to unbind, or `Esc` to cancel; conflicts are cleared automatically and individual or all shortcuts can be reset.
- **Release cleanup:** Stopped uploading legacy `Stopify-*-Portable.exe` artifacts — releases now upload only `Mystify-*-Setup.exe`, `Mystify-*-Portable.exe`, and `SHA256SUMS.txt` (enforced in both `scripts/package-windows.ps1` and `release.yml`).

## Downloads

| File | Use it to |
| --- | --- |
| `Mystify-0.10.7-Setup.exe` | Install Mystify on Windows 10 or 11 |
| `Mystify-0.10.7-Portable.exe` | Run Mystify without installing |
| `SHA256SUMS.txt` | Check the SHA-256 hash of each download |

The Windows builds are unsigned. Compare the SHA-256 hash of your download with its entry in `SHA256SUMS.txt` before running it.
