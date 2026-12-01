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

    // Background services — launch agents, audio drivers, XPC
    // services — run at login whether or not a meeting is active
    // (e.g. Microsoft Teams installs `com.microsoft.teams2.agent` and
    // an `msteamsaudiodevice.driver`, and macOS keeps a FaceTime
    // conversations XPC service alive). Matching those made this
    // check permanently true and blocked breaks forever, so a match
    // only counts for real app processes.
    for (_pid, process) in sys.processes() {
        let pname = process.name().to_string_lossy().to_lowercase();
        let exe = process
            .exe()
            .map(|p| p.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if is_background_service(&pname, &exe) {
            continue;
        }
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

/// True for login-time background services (launch agents, audio
/// drivers, XPC services) whose names can still contain meeting-app
/// substrings — these must never count as an active meeting.
fn is_background_service(name: &str, exe: &str) -> bool {
    exe.contains("xpcservices")
        || exe.contains("launchagents")
        || exe.contains("launchdaemons")
        || exe.contains(".driver")
        || name.ends_with(".agent")
        || name.ends_with(".driver")
        || name.contains("xpcservice")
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

#[cfg(test)]
mod tests {
    use super::is_background_service;

    /// Regression: these run at login on machines with Teams/FaceTime
    /// installed and used to match the meeting scan, keeping
    /// `is_in_meeting` permanently true — which held the countdown at
    /// 00:01 and never started the break window.
    #[test]
    fn background_services_do_not_count_as_meetings() {
        assert!(is_background_service(
            "com.microsoft.teams2.agent",
            "/users/me/library/launchagents/com.microsoft.teams2.agent"
        ));
        assert!(is_background_service(
            "core audio driver (msteamsaudiodevice.driver)",
            "/library/audio/plug-ins/hal/msteamsaudiodevice.driver/contents/macos/msteamsaudiodevice"
        ));
        assert!(is_background_service(
            "com.apple.facetime.ftconversationservice",
            "/system/library/privateframeworks/telephonyutilities.framework/xpcservices/com.apple.facetime.ftconversationservice.xpc/contents/macos/com.apple.facetime.ftconversationservice"
        ));
        // No exe path (proc_pidpath denied): the name alone still
        // identifies agents and drivers.
        assert!(is_background_service("com.example.something.agent", ""));
        assert!(is_background_service("msteamsaudiodevice.driver", ""));
    }

    #[test]
    fn real_meeting_apps_are_not_filtered() {
        assert!(!is_background_service(
            "microsoft teams (work or school)",
            "/applications/microsoft teams (work or school).app/contents/macos/microsoft teams (work or school)"
        ));
        assert!(!is_background_service(
            "teams helper (renderer)",
            "/applications/microsoft teams (work or school).app/contents/frameworks/teams_helpers/teams helper (renderer).app/contents/macos/teams helper (renderer)"
        ));
        assert!(!is_background_service(
            "zoom.us",
            "/applications/zoom.us.app/contents/macos/zoom.us"
        ));
        // Zoom's in-call helper only exists while a call is running.
        assert!(!is_background_service(
            "cpthost",
            "/applications/zoom.us.app/contents/plugins/cpthost.app/contents/macos/cpthost"
        ));
        assert!(!is_background_service("slack", "/applications/slack.app/contents/macos/slack"));
    }
}
