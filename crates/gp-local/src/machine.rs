//! What this machine has, measured where that is quick.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Machine {
    pub cpu: String,
    /// Physical cores. Two threads on one core share its memory port, so they write no faster.
    pub cores: usize,
    pub memory: u64,
    /// Bytes per second that all cores together read from memory. It decides how fast a model writes.
    pub bandwidth: f64,
    /// The kernels that the engine uses here, such as `avx2+fma`.
    pub kernels: String,
}

impl Machine {
    /// Takes about a tenth of a second.
    pub fn detect() -> Self {
        let mut sys = sysinfo::System::new();
        sys.refresh_memory();
        sys.refresh_cpu_all();
        let cpu = sys.cpus().first().map(|c| c.brand().trim().to_owned()).unwrap_or_default();
        // A container can have less memory than the machine it runs on.
        let memory = sys.cgroup_limits().map_or(sys.total_memory(), |c| c.total_memory.min(sys.total_memory()));
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
        let cores = sysinfo::System::physical_core_count().unwrap_or(threads).clamp(1, threads);
        let probe = smiley_core::telem::Machine::cached(cores);
        let bandwidth = best(&crate::store::home().join("machine.json"), &cpu, cores, probe.bandwidth);
        Self { cpu, cores, memory, bandwidth, kernels: probe.simd.into() }
    }

    /// One line for people.
    pub fn summary(&self) -> String {
        format!(
            "{}, {} cores, {:.0} GB of memory",
            if self.cpu.is_empty() { "Unknown processor" } else { &self.cpu },
            self.cores,
            self.memory as f64 / 1e9
        )
    }
}

#[derive(Serialize, Deserialize)]
struct Measured {
    cpu: String,
    cores: usize,
    bandwidth: f64,
}

/// The highest speed seen on this machine. Another program can only make a
/// measurement too low, and a low one would hide good models.
fn best(file: &std::path::Path, cpu: &str, cores: usize, now: f64) -> f64 {
    let old = std::fs::read(file).ok().and_then(|b| serde_json::from_slice::<Measured>(&b).ok());
    let old = old.filter(|m| m.cpu == cpu && m.cores == cores).map_or(0.0, |m| m.bandwidth);
    if now > old {
        let m = Measured { cpu: cpu.into(), cores, bandwidth: now };
        // Without the file, only this run knows the speed.
        let _ = file.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(file, serde_json::to_vec(&m).unwrap_or_default());
    }
    now.max(old)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_busy_moment_does_not_make_the_machine_slow() {
        let file = std::env::temp_dir().join(format!("gp-machine-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&file);
        assert_eq!(best(&file, "x", 4, 40e9), 40e9);
        assert_eq!(best(&file, "x", 4, 4e9), 40e9);
        assert_eq!(best(&file, "another", 4, 4e9), 4e9);
    }
}
