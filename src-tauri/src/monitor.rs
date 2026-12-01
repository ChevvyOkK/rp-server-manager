use serde::Serialize;
use sysinfo::{Pid, System};

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ProcStats {
    /// Percent of one core, as reported by sysinfo (can exceed 100 on multi-core).
    pub cpu_percent: f32,
    pub memory_bytes: u64,
    pub memory_human: String,
}

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KiB", "MiB", "GiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// Keeps one `System` alive: sysinfo computes CPU usage as a delta between refreshes.
pub struct Sampler {
    sys: System,
}

impl Sampler {
    pub fn new() -> Self {
        Self { sys: System::new() }
    }

    pub fn sample(&mut self, pid: u32) -> Option<ProcStats> {
        let pid = Pid::from_u32(pid);
        if !self.sys.refresh_process(pid) {
            return None;
        }
        let p = self.sys.process(pid)?;
        Some(ProcStats {
            cpu_percent: p.cpu_usage(),
            memory_bytes: p.memory(),
            memory_human: format_bytes(p.memory()),
        })
    }
}

impl Default for Sampler {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_bytes() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(1023), "1023 B");
        assert_eq!(format_bytes(1024), "1.0 KiB");
        assert_eq!(format_bytes(1536 * 1024), "1.5 MiB");
        assert_eq!(format_bytes(3 * 1024 * 1024 * 1024), "3.0 GiB");
    }

    #[test]
    fn samples_own_process() {
        let mut s = Sampler::new();
        let stats = s.sample(std::process::id()).expect("own process must be visible");
        assert!(stats.memory_bytes > 0);
    }

    #[test]
    fn unknown_pid_returns_none() {
        assert!(Sampler::new().sample(u32::MAX - 1).is_none());
    }
}
