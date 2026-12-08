# Stretch Guard v0.1.1

A safety-focused fix release. It removes a lockout that could happen when macOS asked for camera access during an enforced break, and turns the camera into an optional nudge instead of a gate.

## Highlights

- **No more camera-permission lockouts** — camera access is now requested in the settings window, with a short preview, when the feature is enabled. On a camera-enabled break the input guard is armed only after the camera has started or definitively failed. If the permission prompt is still open, input stays free.
- **The camera is a nudge, not a gate** — standing or moving finishes a break early. The countdown always ends the break at zero, even if the camera is denied, unavailable, or can't see you.
- **The guard can't outlive the break** — a watchdog releases input and closes the break window after the break duration plus a short grace period if the timer loop or webview stalls.
- **No late arming** — camera acknowledgements and watchdogs are tagged to a per-break generation, so a late signal can't lock a break that has already ended.
- **Honest break UI** — while input is locked, the overlay shows the Esc hint instead of a skip button that cannot be clicked.

## Upgrade notes

- Camera pose detection remains optional and off by default.
- If macOS has already denied camera access, re-enable it under **System Settings → Privacy & Security → Camera**. The app shows this path when the camera is blocked.
- No settings or data migration is required.

## Technical notes

- The input guard is now armed through a handshake with the break window (`arm_break_guard`), tagged with a per-break generation.
- The camera hold and its 5-minute backstop were removed; the break timer is the single source of truth for when a break ends.
- A watchdog force-releases the `CGEventTap` and hides the overlay if a break overruns, even when the timer loop or webview is unresponsive.
- Built with Tauri v2 and Vue 3. Update artifacts are minisign-signed and published to GitHub Releases; the updater polls the `latest.json` manifest.
