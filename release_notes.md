# Stretch Guard v0.2.0

This release gives Stretch Guard a second reason to exist: eye care. Choose what you want to protect — movement, your eyes, or both — and the app adapts its break prompts, adds quiet 20-20-20 micro-breaks, and never locks input for eye rest.

## Highlights

- **Care focus, chosen once** — a first-run question asks whether to protect movement, eyes, or both. Existing installs skip it and keep their current settings. The choice drives break prompts and the eye cadence, and can be changed in Settings at any time.
- **Eye-focused big breaks** — when the focus includes eyes, the full-screen break picks 20-20-20, distance-focus, palming, slow-blink, and screen-reset prompts. The headline changes to “time to rest your eyes,” and the overlay explicitly says you can stay seated.
- **Ambient 20-20-20 card** — a compact, always-on-top card appears every 20–60 minutes with a 20-second eye-rest prompt. It never locks input, never uses the camera, never requests a permission, and dismisses itself. **later** defers the next one by a full interval.
- **Your eye cadence, your rules** — the card can be turned off while keeping eye-focused big breaks; the interval is configurable from 20 to 60 minutes. An optional soft chime (off by default) makes the card noticeable without sounding like an alarm.
- **No stacking** — the eye card is suppressed during pause, stop, meetings, and stretch breaks. If a stretch break is due within two minutes, the card is skipped and the break serves as the eye rest.
- **Private by default** — eye breaks never use the camera. Pose detection remains optional, local, and off by default. No account, no tracking.

## Upgrade notes

- Existing settings are kept. Stores created before this release are treated as already onboarded, so 0.1.x users won’t see the welcome screen again.
- The eye card is on by default for `eyes` and `both`; switch **20-20-20 card** off in Settings if you want the big breaks without the frequent cue.
- The soft chime is off by default. Enable it in Settings, then use **preview** to hear it.
- Optional screen dimming and screen-lock detection are not in 0.2.0; they are planned follow-ups.

## Technical notes

- New ambient `eye_timer` loop, independent of the stretch timer. It resets on pause, stop, stretch breaks, and meetings, and merges with an imminent stretch break instead of stacking overlays.
- New `eye` window with a minimal capability (`core:default` only), positioned on the cursor’s monitor, non-focusable, always-on-top, and auto-hidden.
- New settings: `care_focus`, `eye_interval_minutes`, `eye_micro_breaks`, `eye_sound`, and `onboarded`. Existing stores migrate without losing values; missing keys fall back to movement, 20 minutes, card on, and chime off.
- The eye card never arms the input guard and never touches the camera or permissions.
- Built with Tauri v2 and Vue 3. Update artifacts are minisign-signed and published to GitHub Releases; the updater polls the `latest.json` manifest.
