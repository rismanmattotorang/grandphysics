//! grandphysics: a graphics processor that reads prompts, with the processor always ready to do it instead.
//!
//! Only the layers move. The device takes the embedded tokens, runs every layer, and gives back what the processor would
//! have: the residual stream, and the keys and values in the processor's own cache. So sampling, tool calls, the store of
//! prefixes and the writing of an answer stay as they are, and a device that fails costs one pass and nothing else.

use crate::kv::KvCache;
use std::time::Duration;

/// Fewer tokens than this are read by the processor: moving them costs more than it saves.
pub const MIN_ROWS: usize = 16;

pub trait Offload: Send {
    fn name(&self) -> &str;
    /// Runs all layers on the rows of `x`, which stand at positions `start..` of `kv`, and replaces `x` by the result.
    /// On success the cache holds the new keys and values, and `advance` was called. On failure `x` is as it was.
    fn run(&mut self, kv: &mut KvCache, x: &mut [f32], start: usize) -> Result<(), String>;
    /// The most tokens that one call takes.
    fn max_rows(&self) -> usize;
}

/// The device, and what was learned about it.
pub struct Offloaded {
    device: Option<Box<dyn Offload>>,
    name: String,
    width: usize,
    /// With a trial, one chunk is read by each of the two, and the faster one goes on.
    trial: bool,
    warm: bool,
    device_ns: Option<f64>,
    processor_ns: Option<f64>,
    /// Why the device stopped, if it did.
    pub failed: Option<String>,
    /// Tokens that the device has read.
    pub rows: u64,
}

impl Offloaded {
    pub fn new(device: Box<dyn Offload>, trial: bool) -> Self {
        Self {
            name: device.name().to_string(),
            width: device.max_rows(),
            device: Some(device),
            trial,
            warm: false,
            device_ns: None,
            processor_ns: None,
            failed: None,
            rows: 0,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// Nanoseconds for a token of a full chunk: on the device, and on the processor.
    pub fn speeds(&self) -> (Option<f64>, Option<f64>) {
        (self.device_ns, self.processor_ns)
    }

    /// Whether the device reads the next full chunk.
    pub fn in_use(&self) -> bool {
        self.device.is_some()
            && match (self.trial, self.device_ns, self.processor_ns) {
                (true, Some(_), None) => false,
                (true, Some(d), Some(p)) => d < p,
                _ => true,
            }
    }

    pub(crate) fn run(
        &mut self,
        kv: &mut KvCache,
        rows: usize,
        x: &mut [f32],
        start: usize,
    ) -> bool {
        if rows < MIN_ROWS || rows > self.width || !self.in_use() {
            return false;
        }
        let Some(device) = &mut self.device else {
            return false;
        };
        let t = std::time::Instant::now();
        match device.run(kv, x, start) {
            Ok(()) => {
                self.rows += rows as u64;
                // The first pass also prepares the programs of the device, so it does not count.
                if self.warm && rows == self.width && self.device_ns.is_none() {
                    self.device_ns = Some(t.elapsed().as_nanos() as f64 / rows as f64);
                }
                self.warm = true;
                true
            }
            Err(e) => {
                self.failed = Some(e);
                self.device = None;
                false
            }
        }
    }

    pub(crate) fn ran_here(&mut self, rows: usize, time: Duration) {
        if rows == self.width && self.device_ns.is_some() && self.processor_ns.is_none() {
            self.processor_ns = Some(time.as_nanos() as f64 / rows as f64);
            // A device that lost gives its memory back.
            if self.trial && !self.in_use() {
                self.device = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kv::KvPrec;

    /// Adds one to each number, slowly or quickly, and fails at the position it is told.
    struct Fake {
        wait: Duration,
        fails_at: usize,
    }
    impl Offload for Fake {
        fn name(&self) -> &str {
            "fake"
        }
        fn max_rows(&self) -> usize {
            64
        }
        fn run(&mut self, kv: &mut KvCache, x: &mut [f32], start: usize) -> Result<(), String> {
            if start == self.fails_at {
                return Err("lost".into());
            }
            std::thread::sleep(self.wait);
            x.iter_mut().for_each(|v| *v += 1.0);
            kv.advance(start + x.len());
            Ok(())
        }
    }

    fn read(off: &mut Offloaded, kv: &mut KvCache, chunk: usize, rows: usize) -> bool {
        let mut x = vec![0.0; rows];
        let by_device = off.run(kv, rows, &mut x, chunk * 64);
        assert_eq!(
            x[0] == 1.0,
            by_device,
            "a device that fails leaves the numbers alone"
        );
        by_device
    }

    #[test]
    fn the_faster_one_reads_and_a_failure_ends_it() {
        let cache = || KvCache::new(KvPrec::F16, 1, 1, 8, 1024);
        let device = |ms, fails_at| {
            Box::new(Fake {
                wait: Duration::from_millis(ms),
                fails_at,
            })
        };
        for (ms, wins) in [(1, true), (40, false)] {
            let (mut off, mut kv) = (Offloaded::new(device(ms, usize::MAX), true), cache());
            assert!(
                !read(&mut off, &mut kv, 0, 4),
                "a few tokens stay on the processor"
            );
            assert!(
                read(&mut off, &mut kv, 0, 64),
                "the first chunk prepares the device"
            );
            assert!(read(&mut off, &mut kv, 1, 64), "the second is timed");
            assert!(
                !read(&mut off, &mut kv, 2, 64),
                "the processor reads one to compare"
            );
            off.ran_here(64, Duration::from_millis(10));
            assert_eq!(read(&mut off, &mut kv, 3, 64), wins);
        }
        let (mut off, mut kv) = (Offloaded::new(device(0, 64), false), cache());
        assert!(read(&mut off, &mut kv, 0, 64));
        assert!(!read(&mut off, &mut kv, 1, 64));
        assert!(!read(&mut off, &mut kv, 2, 64), "it is not asked again");
        assert_eq!(off.failed.as_deref(), Some("lost"));
    }
}
