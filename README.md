# Stretch Guard 🌿

A desktop app that reminds you to stretch and move during long work sessions. Lives in your system tray, locks your screen on a schedule, detects meetings so it won't interrupt you, and optionally uses your camera to check if you're actually stretching.

## Features

- ⏱ **Configurable timer** — set work intervals (15 min – 3 hours) and break durations (5–30 min)
- 🔒 **Screen lock** — optionally locks your screen when it's break time
- 📞 **Meeting detection** — automatically pauses when Teams, Zoom, Slack, or other meeting apps are active
- 🖥 **System tray** — runs quietly in the background with quick-access menu
- 📷 **Camera pose detection** — optional MediaPipe-powered sitting/standing/movement detection
- 🧘 **Stretch suggestions** — randomized exercise prompts for each break

## Tech Stack

- **Frontend:** Vue 3 (Composition API)
- **Backend:** Rust + Tauri v2
- **Pose Detection:** MediaPipe Pose running in the webview (WASM, fully local)

## Prerequisites

- [Rust](https://rustup.rs/) (1.70+)
- [Node.js](https://nodejs.org/) (18+)

## Setup

```bash
# Install frontend dependencies
pnpm install

# Run in development mode
pnpm tauri dev

# Build for production
pnpm tauri build
```

> The Python pose-detection sidecar in `sidecar/` is kept as an optional
> alternative backend — it is not required or wired in by default.

## Project Structure

```
stretch-guard/
├── src/                        # Vue frontend
│   ├── App.vue                 # Root — routes by window (settings vs break)
│   ├── composables/
│   │   ├── useTauriEvent.js    # Lifecycle-safe event subscriptions
│   │   └── usePoseDetection.js # Webview pose detection (MediaPipe WASM)
│   ├── views/
│   │   ├── Settings.vue        # Timer config & status (main window)
│   │   ├── BreakWindow.vue     # Break lifecycle (fullscreen break window)
│   │   └── BreakOverlay.vue    # Full-screen break prompt + camera preview
│   └── components/
│       └── CountdownTimer.vue  # Reusable countdown display
├── src-tauri/                  # Rust backend
│   ├── src/
│   │   ├── main.rs             # Entry point
│   │   ├── lib.rs              # Tauri setup & tray wiring
│   │   ├── commands.rs         # IPC command handlers
│   │   ├── timer.rs            # Timer state machine & break logic
│   │   ├── system.rs           # Meeting detection & screen lock
│   │   ├── utils.rs            # Settings persistence helpers
│   │   └── models.rs           # Shared data structures
│   └── tauri.conf.json         # Tauri configuration
├── public/mediapipe/           # Vendored pose model (offline)
└── sidecar/                    # Optional Python pose detection (not wired in)
    ├── pose_detector.py        # MediaPipe pose analysis
    └── requirements.txt
```

## Configuration

All settings are adjustable from the UI and persist across restarts. The app starts minimized to the system tray.

| Setting | Range | Default |
|---------|-------|---------|
| Work interval | 15–180 min | 60 min |
| Break duration | 5–30 min | 10 min |
| Camera detection | on/off | off |

## Meeting Detection

The app scans for running processes of known meeting applications:
- Microsoft Teams
- Zoom
- Google Meet (browser-based)
- Slack (huddles)
- Discord
- WebEx, FaceTime, Skype

When a meeting is detected, breaks are paused and fire as soon as the meeting ends.

## Camera Pose Detection

When enabled, breaks open in a dedicated fullscreen, always-on-top window
that runs MediaPipe Pose **entirely in the app's webview** (WASM, GPU-accelerated
with CPU fallback):

1. Detects if you're **sitting**, **standing**, or **moving**
2. Shows a mirrored camera preview with live feedback
3. Encourages you to actually get up and stretch

The camera runs at ~2 FPS and is only on while a break is visible — closing
or skipping the break releases the camera immediately. All processing is
local — no data leaves your machine.

> Packaging note: a bundled macOS build needs `NSCameraUsageDescription`
> in its Info.plist for camera access (Tauri v2 does not set it via
> `tauri.conf.json`; merge a custom plist at packaging time).

## License

MIT
