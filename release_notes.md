# Stretch Guard v0.1.0

First public release. Stretch Guard is a desktop app that reminds you to stretch and move during long work sessions — it lives in your system tray, enforces breaks on a schedule, stays quiet during meetings, and can use your camera to check that you actually stood up.

## Highlights

- **Scheduled, enforced breaks** — pick a work interval (15 min – 3 h) and a break length (5–30 min). When a break fires, a full-screen overlay takes over; on macOS input is blocked system-wide until the break is over, with Escape always available as the emergency exit.
- **Meeting aware** — the timer automatically pauses while Teams, Zoom, Slack huddles, Discord, WebEx, FaceTime, or Skype are running, and the missed break fires as soon as the meeting ends.
- **Optional camera verification** — MediaPipe Pose runs entirely on your machine (WASM, nothing leaves the device) and holds the break open until you're standing or moving. A built-in backstop guarantees the break always ends, even when the camera is broken or denied.
- **Live tray control** — a countdown to the next break plus start/pause/resume and "take a break now" directly from the tray menu. Pause keeps your elapsed progress, and the tray and settings window can never disagree.
- **In-app updates** — Stretch Guard quietly checks GitHub Releases shortly after launch and offers a one-click download with live progress and a restart step when a new version appears. Checks are silent when offline or when no release is available yet.

## Technical Notes

- Built with Tauri v2 (Rust backend) and Vue 3; pose detection runs inside the webview via MediaPipe Tasks Vision.
- Update artifacts are minisign-signed and published to GitHub Releases; the updater polls the `latest.json` manifest.
- The release pipeline produces Apple Silicon and Intel macOS builds plus Windows (NSIS) and Linux (deb/rpm/AppImage) packages, all checksummed.
