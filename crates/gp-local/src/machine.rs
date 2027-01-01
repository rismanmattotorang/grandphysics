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
        Self { cpu, cores, memory, bandwidth: probe.bandwidth, kernels: probe.simd.into() }
    }

    /// One line for people.
    pub fn summary(&self) -> String {
        format!(
            "{}, {} cores, {:.0} GB of memory read at {:.0} GB/s, engine kernels: {}",
            if self.cpu.is_empty() { "Unknown processor" } else { &self.cpu },
            self.cores,
            self.memory as f64 / 1e9,
            self.bandwidth / 1e9,
            self.kernels
        )
    }
}
