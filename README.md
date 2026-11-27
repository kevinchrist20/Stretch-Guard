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
- **Pose Detection:** Python sidecar (OpenCV + MediaPipe)

## Prerequisites

- [Rust](https://rustup.rs/) (1.70+)
- [Node.js](https://nodejs.org/) (18+)
- Python 3.10+ (for camera features)

## Setup

```bash
# Install frontend dependencies
npm install

# Install Python dependencies (for camera features)
cd sidecar
pip install -r requirements.txt
cd ..

# Run in development mode
npm run tauri dev

# Build for production
npm run tauri build
```

## Project Structure

```
stretch-guard/
├── src/                        # Vue frontend
│   ├── App.vue                 # Root — routes between settings & break
│   ├── composables/
│   │   └── useTauriEvent.js    # Lifecycle-safe event subscriptions
│   ├── views/
│   │   ├── Settings.vue        # Timer config & status
│   │   └── BreakOverlay.vue    # Full-screen break prompt
│   └── components/
│       └── CountdownTimer.vue  # Reusable countdown display
├── src-tauri/                  # Rust backend
│   ├── src/
│   │   ├── main.rs             # Entry point
│   │   ├── lib.rs              # Tauri setup, commands, tray
│   │   ├── timer.rs            # Timer engine & break logic
│   │   ├── system.rs           # Meeting detection & screen lock
│   │   └── models.rs           # Shared data structures
│   └── tauri.conf.json         # Tauri configuration
└── sidecar/                    # Python pose detection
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

When enabled, the Python sidecar uses MediaPipe Pose to:
1. Detect if you're **sitting**, **standing**, or **moving**
2. Provide real-time feedback during breaks
3. Encourage you to actually get up and stretch

The camera runs at ~2 FPS to minimize CPU usage. All processing is local — no data leaves your machine.

## License

MIT
