//! Zero-`unsafe` process physical memory footprint sampling.
//!
//! On macOS this reads `RUsageInfoV4::ri_phys_footprint` via `libproc` (`proc_pid_rusage`),
//! matching macOS Activity Monitor's Memory column without spawning external commands.

/// Samples the physical memory usage of `pid` in bytes.
///
/// Returns `None` if `pid` is invalid, no longer exists, or cannot be inspected by the current user.
#[must_use]
pub fn process_memory_bytes(pid: u32) -> Option<u64> {
    if pid == 0 {
        return None;
    }
    process_memory_bytes_impl(pid)
}

/// Samples the physical memory usage of the current process in bytes.
#[must_use]
pub fn current_process_memory_bytes() -> Option<u64> {
    process_memory_bytes(std::process::id())
}

#[cfg(target_os = "macos")]
fn process_memory_bytes_impl(pid: u32) -> Option<u64> {
    let pid_i32 = i32::try_from(pid).ok()?;
    let usage =
        libproc::pid_rusage::pidrusage::<libproc::pid_rusage::RUsageInfoV4>(pid_i32).ok()?;
    (usage.ri_phys_footprint > 0).then_some(usage.ri_phys_footprint)
}

#[cfg(target_os = "linux")]
fn process_memory_bytes_impl(pid: u32) -> Option<u64> {
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    parse_linux_vmrss_bytes(&status).filter(|&bytes| bytes > 0)
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn process_memory_bytes_impl(_pid: u32) -> Option<u64> {
    None
}

#[cfg(any(target_os = "linux", test))]
fn parse_linux_vmrss_bytes(status: &str) -> Option<u64> {
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            return rest
                .split_whitespace()
                .next()
                .and_then(|kb| kb.parse::<u64>().ok())
                .map(|kb| kb.saturating_mul(1024));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;

    #[test]
    fn current_process_memory_returns_plausible_byte_count() {
        let bytes = current_process_memory_bytes()
            .expect("current process memory footprint should be readable");
        // Guard against unit mistakes (e.g. reporting KB as bytes or multiplying bytes by 1024).
        assert!(
            bytes >= 256 * 1024,
            "current process memory unexpectedly tiny (unit error?): {bytes} bytes"
        );
        assert!(
            bytes < 8 * 1024 * 1024 * 1024,
            "current process memory unexpectedly huge (unit error?): {bytes} bytes"
        );
    }

    #[test]
    fn invalid_or_exited_pid_returns_none() {
        assert_eq!(process_memory_bytes(0), None);
        assert_eq!(process_memory_bytes(u32::MAX), None);

        #[cfg(unix)]
        {
            let mut child = std::process::Command::new("/usr/bin/true")
                .spawn()
                .expect("spawn /usr/bin/true");
            let exited_pid = child.id();
            let _ = child.wait();
            assert_eq!(
                process_memory_bytes(exited_pid),
                None,
                "reaped child pid {exited_pid} should return None"
            );
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn samples_live_child_process_phys_footprint_independently() {
        let mut child = std::process::Command::new("/bin/sleep")
            .arg("10")
            .spawn()
            .expect("spawn /bin/sleep");
        let child_pid = child.id();
        assert_ne!(child_pid, std::process::id());

        // Give the spawned process a brief moment to exec so its footprint is populated.
        let mut sampled = None;
        for _ in 0..20 {
            if let Some(bytes) = process_memory_bytes(child_pid) {
                sampled = Some(bytes);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }

        let _ = child.kill();
        let _ = child.wait();

        let bytes = sampled.expect("child process phys_footprint should be readable on macOS");
        assert!(
            (64 * 1024..1024 * 1024 * 1024).contains(&bytes),
            "child process footprint out of plausible byte range: {bytes}"
        );
    }

    #[test]
    fn parses_linux_vmrss_status_lines() {
        let sample = "Name:\tmeow\nVmSize:\t123456 kB\nVmRSS:\t   9024 kB\n";
        assert_eq!(parse_linux_vmrss_bytes(sample), Some(9_024 * 1024));
        assert_eq!(parse_linux_vmrss_bytes("Name:\tmeow\n"), None);
    }
}
