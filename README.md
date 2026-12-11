# Stretch Guard 🌿

A desktop app that reminds you to stretch and move during long work sessions. Lives in your system tray, enforces breaks on a schedule, detects meetings so it won't interrupt you, and can optionally use your camera to finish a break early when you stand up.

## Features

- ⏱ **Configurable timer** — set work intervals (15 min – 3 hours) and break durations (5–30 min)
- ⏸ **Pause / resume** — step away without losing your progress; the tray and the UI stay in sync
- 📊 **Live tray countdown** — time until the next break, right in the tray menu
- 🔒 **Enforced breaks** — while a break runs, keyboard/mouse input is blocked system-wide (macOS Accessibility permission) until the break timer reaches zero. Escape is always available
- 📞 **Meeting detection** — automatically pauses when Teams, Zoom, Slack, or other meeting apps are active
- 🔄 **In-app updates** — a silent check after launch; when a new release is found, a banner offers download with live progress and restart-to-apply
- 🖥 **System tray** — runs quietly in the background with quick-access menu
- 📷 **Camera pose detection (optional)** — MediaPipe-powered sitting/standing/movement detection; standing up finishes a break early, but can never keep you locked past the timer
- 🎯 **Care focus** — choose movement, eye rest, or both; the break prompt adapts
- 👁 **Eye micro-breaks** — a quiet 20-second 20-20-20 card every 20–60 min, with an optional soft chime; never locks input or uses the camera
- 🧘 **Stretch suggestions** — randomized, care-focus-aware prompts for each break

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
│   ├── App.vue                 # Root — routes by window (settings / break / eye)
│   ├── composables/
│   │   ├── useTauriEvent.js    # Lifecycle-safe event subscriptions
│   │   └── usePoseDetection.js # Webview pose detection (MediaPipe WASM)
│   ├── views/
│   │   ├── Settings.vue        # Timer config & status (main window)
│   │   ├── Onboarding.vue      # First-run care-focus question
│   │   ├── BreakWindow.vue     # Break lifecycle (fullscreen break window)
│   │   ├── BreakOverlay.vue    # Full-screen break prompt + camera preview
│   │   └── EyeBreakWindow.vue  # Ambient 20-20-20 card (eye window)
│   └── components/
│       └── CountdownTimer.vue  # Reusable countdown display
├── src-tauri/                  # Rust backend
│   ├── src/
│   │   ├── main.rs             # Entry point
│   │   ├── lib.rs              # Tauri setup & tray wiring
│   │   ├── commands.rs         # IPC command handlers
│   │   ├── timer.rs            # Timer state machine & break logic
│   │   ├── eye_timer.rs        # Ambient 20-20-20 cadence
│   │   ├── tray.rs             # Live tray menu items (countdown, pause)
│   │   ├── input_guard.rs      # macOS CGEventTap input blocking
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
| Care focus | movement / eyes / both | movement |
| Eye break interval | 20–60 min | 20 min |
| 20-20-20 card | on/off | on |
| Soft chime | on/off | off |

## Care Focus

Choose what a break is for:

- **move more** — posture and circulation prompts.
- **rest my eyes** — 20-20-20, distance focus, palming, and slow-blink prompts. You can stay seated.
- **both** — a mix of movement and eye-rest prompts.

The choice persists across restarts and drives the prompt shown in the full-screen break. The camera remains optional and independent — the eye prompts never require it.

On first launch, Stretch Guard opens once and asks what you want to protect. Existing installs skip the question and keep their current settings.

When the focus includes eyes, Stretch Guard also shows a quiet 20-second card every 20–60 minutes (the 20-20-20 rule). The card can be turned off independently if you want eye-focused big breaks without the frequent cue. It appears in the top-right, never locks input, never uses the camera, and dismisses itself. **later** defers the next one by a full interval; an optional soft chime is off by default. The preview button in Settings shows what it looks like. A stretch break counts as an eye break; if one is due within two minutes, the ambient card is skipped rather than stacked.

## Meeting Detection

The app scans for running processes of known meeting applications:
- Microsoft Teams
- Zoom
- Google Meet (browser-based)
- Slack (huddles)
- Discord
- WebEx, FaceTime, Skype

When a meeting is detected, breaks are paused and fire as soon as the meeting ends.

## Pause, Tray Countdown & Enforced Breaks

The tray menu mirrors the engine live — no need to open the app:

- A non-clickable status line shows the countdown: `next break in 59:32`,
  `paused · 59:32`, `break · 09:59`, or `timer stopped`
- **Pause** holds the countdown and keeps your elapsed time; the item flips
  to **Resume**. Breaks themselves are never pausable.
- Settings window changes are event-driven, so the tray and the UI can't
  disagree about the timer state.

While a break is running, the settings window hides and the fullscreen
break window takes over. On macOS, breaks are enforced with a `CGEventTap`
(input guard): keyboard, clicks and scrolling are swallowed system-wide
while the overlay is up. Two things still get through:

- **Escape** — the emergency exit; always ends the break
- **Mouse movement** — so the cursor doesn't feel frozen (clicks don't work)

The input guard needs the **Accessibility** permission. Without it, the
break still runs but is only enforced by the fullscreen always-on-top
window; the overlay shows an amber badge that opens the right System
Settings pane. Permission is picked up automatically — even mid-break.

With the camera enabled, the guard is armed only after the camera has
started or definitively failed. That way a macOS camera permission prompt
never appears behind locked input. If the overlay never confirms, the
break stays unenforced — failing open is always better than trapping
someone. A watchdog releases the guard (and closes the break window) if
the timer loop or webview gets stuck.

With the camera enabled, standing or moving finishes the break early. It
is a nudge, not a gate: when the countdown reaches zero the break always
ends, whether or not the camera can see you.

## Camera Pose Detection

When enabled, breaks open in a dedicated fullscreen, always-on-top window
that runs MediaPipe Pose **entirely in the app's webview** (WASM, GPU-accelerated
with CPU fallback):

1. Detects if you're **sitting**, **standing**, or **moving**
2. Shows a mirrored camera preview with live feedback
3. Finishes the break early when you stand up or move — the timer still
   ends it at zero

Turning the camera on in Settings asks for macOS permission right there,
in the normal window, with a short preview — so a first-time prompt
doesn't have to arrive mid-break.

The camera runs at ~2 FPS and is only on while a break is visible — closing
or skipping the break releases the camera immediately. All processing is
local — no data leaves your machine.

> Camera note: `src-tauri/Info.plist` declares `NSCameraUsageDescription`, which
> macOS requires for `getUserMedia` — Tauri embeds it in both dev and bundled
> builds. If macOS has already denied camera access (no prompt re-appears on
> retry), re-enable it under System Settings → Privacy & Security → Camera.
> A signed, bundled build additionally needs the `com.apple.security.device.camera`
> entitlement (`bundle.macOS.entitlements`).

## License

MIT
