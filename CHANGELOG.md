# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.1] - 2026-12-08

### Fixed

- Enforced breaks could lock the machine behind an unanswerable macOS camera permission prompt: the input guard was armed before the camera started, so clicks were swallowed while the system dialog was open. Camera permission is now requested in the settings window, and the guard is armed only after the camera has started or definitively failed.
- The input guard could remain active if the timer loop or break webview stalled. A watchdog now releases the guard and closes the break window after the break duration plus 30 seconds.
- A late camera acknowledgement could arm the guard after the break had been dismissed. Guard arming is now tagged with a per-break generation and re-checked immediately after arming.
- The break overlay showed a "skip break" button that could not be clicked while the input guard was active. It now shows the Esc hint instead.

### Changed

- Camera pose detection is now a nudge rather than a gate: standing or moving finishes a break early, but the camera can never hold a break past the countdown.
- The camera permission flow now includes a short preview in the settings window and clearer denied/unavailable states.
- `break-started` now carries the camera setting and break generation, so the break window no longer re-reads settings mid-break.

## [0.1.0] - 2026-12-01

### Added

- Configurable stretch timer: work intervals of 15–180 minutes and break durations of 5–30 minutes, persisted across restarts.
- Enforced full-screen breaks: a dedicated always-on-top break window with randomized stretch prompts; on macOS, keyboard, mouse and scrolling are blocked system-wide via a `CGEventTap` until the break ends (Escape is always available as the emergency exit, and mouse movement is never frozen).
- Optional camera pose detection: MediaPipe Pose runs entirely in the webview (WASM, fully local) and holds the break open until you actually stand up or move; a 5-minute backstop guarantees the break always ends even with a broken or denied camera.
- Live tray menu: countdown to the next break, start/pause/resume, break now, and quit — all without opening the settings window.
- Pause/resume that keeps elapsed progress, with the tray and the settings UI kept in sync through backend-owned state events.
- Meeting detection: automatically pauses the timer while Teams, Zoom, Slack huddles, Discord, WebEx, FaceTime, or Skype are running, and fires the missed break as soon as the meeting ends.
- In-app auto-update: a silent check runs shortly after launch against GitHub Releases; when a new version is found, a dismissible settings-window banner offers download with live progress and a restart-and-update step (Tauri updater + process plugins, minisign-signed artifacts).
- macOS Accessibility permission handling: an amber badge surfaces the required permission, and grant is picked up automatically — even mid-break.

### Changed

- App starts minimized to the system tray (macOS accessory app, no Dock icon); closing the settings window hides it instead of quitting.
