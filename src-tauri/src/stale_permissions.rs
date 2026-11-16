//! Clears stale macOS privacy approvals left by a previous build.
//!
//! Builds are ad-hoc signed, so macOS ties the Accessibility / Input Monitoring
//! approval to that exact build. After an update System Settings still shows
//! TalknGo switched on, but the approval belongs to the old binary and the new
//! one is not trusted. Re-granting then needs the switch turned off and on by
//! hand. When the running build is not trusted, we reset our own entries so the
//! permission prompt starts clean and the switch shows its real (off) state.

/// TCC services whose approval is lost on every ad-hoc signed update.
/// Microphone is left alone: it is not tied to the code signature the same way.
const SERVICES: [&str; 3] = ["Accessibility", "ListenEvent", "PostEvent"];

/// `tccutil` invocations (one argument list each) that clear this app's
/// stale approvals, or none when the build is already trusted.
pub fn reset_commands(trusted: bool, bundle_id: &str) -> Vec<[String; 3]> {
    if trusted || bundle_id.is_empty() {
        return Vec::new();
    }
    SERVICES
        .iter()
        .map(|service| {
            [
                "reset".to_string(),
                (*service).to_string(),
                bundle_id.to_string(),
            ]
        })
        .collect()
}

#[cfg(target_os = "macos")]
fn is_trusted() -> bool {
    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        fn AXIsProcessTrusted() -> bool;
    }
    // SAFETY: AXIsProcessTrusted takes no arguments and only reads state.
    unsafe { AXIsProcessTrusted() }
}

/// Runs at startup. Only acts when the build is not trusted for Accessibility.
#[cfg(target_os = "macos")]
pub fn clear_if_stale(bundle_id: &str) {
    for args in reset_commands(is_trusted(), bundle_id) {
        match std::process::Command::new("/usr/bin/tccutil")
            .args(&args)
            .output()
        {
            Ok(out) if out.status.success() => {
                log::info!("Cleared stale {} approval for {}", args[1], bundle_id)
            }
            Ok(out) => log::warn!(
                "tccutil reset {} failed: {}",
                args[1],
                String::from_utf8_lossy(&out.stderr).trim()
            ),
            Err(e) => log::warn!("Could not run tccutil: {e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trusted_build_resets_nothing() {
        assert!(reset_commands(true, "com.grizzlytec.talkngo").is_empty());
    }

    #[test]
    fn untrusted_build_resets_accessibility_and_input_monitoring() {
        let cmds = reset_commands(false, "com.grizzlytec.talkngo");
        let services: Vec<&str> = cmds.iter().map(|c| c[1].as_str()).collect();
        assert_eq!(services, ["Accessibility", "ListenEvent", "PostEvent"]);
        assert!(cmds
            .iter()
            .all(|c| c[0] == "reset" && c[2] == "com.grizzlytec.talkngo"));
    }

    #[test]
    fn missing_bundle_id_resets_nothing() {
        assert!(reset_commands(false, "").is_empty());
    }
}
