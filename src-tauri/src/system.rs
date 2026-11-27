use sysinfo::System;

/// Checks if the user is likely in a video/audio meeting.
///
/// Strategy: scan running processes for known meeting apps
/// that are actively running. On macOS we could also check
/// CoreAudio for active microphone usage, but process scanning
/// covers the main use case cross-platform.
pub fn is_in_meeting() -> bool {
    let mut sys = System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);

    // Known meeting process names (lowercase for comparison)
    let meeting_processes = [
        // Microsoft Teams
        "teams",
        "ms-teams",
        "microsoft teams",
        // Zoom
        "zoom.us",
        "zoom",
        "cpthost",         // Zoom helper
        // Google Meet (runs in browser, check for specific helper)
        "google meet",
        // Slack (huddle)
        "slack",
        // Discord
        "discord",
        // WebEx
        "webexmta",
        "cisco webex",
        // FaceTime
        "facetime",
        // Skype
        "skype",
    ];

    for (_pid, process) in sys.processes() {
        let pname = process.name().to_string_lossy().to_lowercase();
        for meeting in &meeting_processes {
            if pname.contains(meeting) {
                // For apps like Slack/Discord that may be open but not in a call,
                // we check if they're using significant CPU (mic/camera active).
                // A rough heuristic: > 5% CPU likely means active call.
                let cpu = process.cpu_usage();
                if *meeting == "slack" || *meeting == "discord" {
                    if cpu > 5.0 {
                        return true;
                    }
                } else {
                    // Teams/Zoom/Meet — if running, assume meeting
                    return true;
                }
            }
        }
    }

    false
}

/// Lock the screen based on the current OS.
#[allow(dead_code)]
pub fn lock_screen() {
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("pmset")
            .arg("displaysleepnow")
            .spawn()
            .ok();
    }

    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("rundll32.exe")
            .args(["user32.dll,LockWorkStation"])
            .spawn()
            .ok();
    }

    #[cfg(target_os = "linux")]
    {
        // Try loginctl first, fall back to xdg-screensaver
        let result = std::process::Command::new("loginctl")
            .arg("lock-session")
            .spawn();
        if result.is_err() {
            std::process::Command::new("xdg-screensaver")
                .arg("lock")
                .spawn()
                .ok();
        }
    }
}
