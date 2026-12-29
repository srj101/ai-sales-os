use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemorySnapshot {
    pub total_mb: Option<u64>,
    pub used_mb: Option<u64>,
    pub pressure: String, // "normal" | "warning" | "critical"
}

impl MemorySnapshot {
    pub fn should_throttle_local_ai(&self) -> bool {
        self.pressure != "normal"
    }
}

/// Parses macOS `sysctl -n hw.memsize` output and `vm_stat` page counts into MB.
pub fn parse_macos_memory(hw_memsize: &str, vm_stat: &str) -> MemorySnapshot {
    let total_bytes: Option<u64> = hw_memsize.trim().parse().ok();
    let total_mb = total_bytes.map(|b| b / (1024 * 1024));

    let page_size: u64 = vm_stat
        .lines()
        .next()
        .and_then(|l| {
            let marker = "page size of ";
            let start = l.find(marker)? + marker.len();
            l[start..].split_whitespace().next()?.parse().ok()
        })
        .unwrap_or(16384);

    let parse_pages = |label: &str| -> u64 {
        vm_stat
            .lines()
            .find(|l| l.starts_with(label))
            .and_then(|l| l.split(':').nth(1))
            .and_then(|v| v.trim().trim_end_matches('.').parse::<u64>().ok())
            .unwrap_or(0)
    };

    let active = parse_pages("Pages active");
    let wired = parse_pages("Pages wired down");
    let compressed = parse_pages("Pages occupied by compressor");
    let used_bytes = (active + wired + compressed).saturating_mul(page_size);
    let used_mb = Some(used_bytes / (1024 * 1024));

    let pressure = match (used_mb, total_mb) {
        (Some(u), Some(t)) if t > 0 => {
            let pct = (u as f64) / (t as f64);
            if pct >= 0.88 {
                "critical"
            } else if pct >= 0.78 {
                "warning"
            } else {
                "normal"
            }
        }
        _ => "normal",
    }
    .to_string();

    MemorySnapshot {
        total_mb,
        used_mb,
        pressure,
    }
}

/// Samples current macOS unified RAM usage without external dependencies.
pub fn sample_macos_memory() -> MemorySnapshot {
    let hw = std::process::Command::new("sysctl")
        .args(["-n", "hw.memsize"])
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    let vm = std::process::Command::new("vm_stat")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    parse_macos_memory(&hw, &vm)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_macos_vm_stat_and_flags_pressure() {
        let vm = "Mach Virtual Memory Statistics: (page size of 16384 bytes)\n\
Pages active:                           350000.\n\
Pages wired down:                       200000.\n\
Pages occupied by compressor:           300000.\n";
        let snap = parse_macos_memory("17179869184", vm);
        assert_eq!(snap.total_mb, Some(16384));
        assert!(snap.used_mb.unwrap() > 12000);
        assert_eq!(snap.pressure, "warning");
        assert!(snap.should_throttle_local_ai());
    }
}
