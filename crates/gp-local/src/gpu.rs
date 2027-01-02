//! A graphics processor that reads prompts for a local model, through Vulkan, Metal or Direct3D 12.
//!
//! The weights move once. For each chunk of a prompt the device runs all layers with the same integer arithmetic as
//! the processor, and the new keys and values come back to the processor's cache. The answer is then written by the
//! processor, which is as fast at one token at a time and needs no copy. See `smiley_core::offload` for what happens
//! when a device fails or is slower.

use anyhow::{Context, Result, anyhow, bail, ensure};
use smiley_core::gguf::{Format, f16};
use smiley_core::kv::{KvCache, KvPrec};
use smiley_core::model::{Matrix, Model};
use smiley_core::offload::Offload;
use std::sync::{Arc, Mutex, PoisonError};
use wgpu::util::DeviceExt;

/// Tokens in one pass, the same as the engine's chunk.
const ROWS: usize = smiley_core::serve::PREFILL_CHUNK;
/// Layers in one submission. Systems stop a device that does not answer for some seconds.
const LAYERS_AT_ONCE: usize = 6;

const MATMUL: &str = include_str!("gpu/matmul.wgsl");
const QUANTISE: &str = include_str!("gpu/quantise.wgsl");
const ATTENTION: &str = include_str!("gpu/attention.wgsl");

type Buffer = wgpu::Buffer;

/// The first thing that went wrong on the device, whenever the driver says it.
#[derive(Clone, Default)]
struct Wrong(Arc<Mutex<Option<String>>>);

impl Wrong {
    /// Without this, an error of the driver would end the program.
    fn listen(device: &wgpu::Device) -> Self {
        let wrong = Self::default();
        let heard = wrong.clone();
        device.on_uncaptured_error(Arc::new(move |e| heard.say(e.to_string())));
        let heard = wrong.clone();
        device.set_device_lost_callback(move |_, why| heard.say(format!("the device was lost: {why}")));
        wrong
    }
    fn say(&self, e: String) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).get_or_insert(e);
    }
    fn heard(&self) -> Option<String> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

struct Kernels {
    nibbles: wgpu::ComputePipeline,
    bytes: wgpu::ComputePipeline,
    quantise: wgpu::ComputePipeline,
    renorm: wgpu::ComputePipeline,
    rotate: wgpu::ComputePipeline,
    score: wgpu::ComputePipeline,
    mix: wgpu::ComputePipeline,
}

/// One program with its data. The number of tokens decides how many groups run.
struct Pass {
    kernel: fn(&Kernels) -> &wgpu::ComputePipeline,
    group: wgpu::BindGroup,
    across: u32,
    /// Tokens that one group takes, and whether they are counted in `x` or `y`.
    tokens: u32,
    in_x: bool,
}

struct Shape {
    layers: usize,
    kv_heads: usize,
    /// Bytes that one position of one head takes, for keys or for values.
    position: usize,
    context: usize,
    width: usize,
}

pub struct Gpu {
    name: String,
    device: wgpu::Device,
    queue: wgpu::Queue,
    kernels: Kernels,
    shape: Shape,
    step: Buffer,
    x: Buffer,
    /// Keys and values of each pass over each layer.
    cache: Vec<[Buffer; 2]>,
    passes: Vec<Vec<Pass>>,
    back: Buffer,
    wrong: Wrong,
    /// What the device holds: the cache's stamp, and the positions that are filled.
    holds: (u64, usize),
}

/// Whether the device is a real graphics processor. A program that only imitates one is never faster.
fn real(info: &wgpu::AdapterInfo) -> bool {
    matches!(info.device_type, wgpu::DeviceType::DiscreteGpu | wgpu::DeviceType::IntegratedGpu)
}

impl Gpu {
    /// Puts the model on the best device. `context` is the length of the engine's caches, and `any` also takes a
    /// device that is only imitated, for tests.
    pub fn open(model: &Model, context: usize, any: bool) -> Result<Self> {
        let options = wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        };
        let adapter = pollster::block_on(wgpu::Instance::default().request_adapter(&options))
            .context("this machine has no graphics processor that programs can use")?;
        let info = adapter.get_info();
        ensure!(any || real(&info), "{} is not a graphics processor", info.name);
        let limits = adapter.limits();
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("local model"),
            required_limits: wgpu::Limits {
                max_buffer_size: limits.max_buffer_size,
                max_storage_buffer_binding_size: limits.max_storage_buffer_binding_size,
                ..wgpu::Limits::default()
            },
            ..Default::default()
        }))?;
        let wrong = Wrong::listen(&device);
        let gpu =
            Self::build(format!("{} ({:?})", info.name, info.backend), device, queue, model, context, wrong.clone());
        match wrong.heard() {
            Some(e) => bail!("{}: {e}", info.name),
            None => gpu,
        }
    }

    fn build(
        name: String,
        device: wgpu::Device,
        queue: wgpu::Queue,
        model: &Model,
        context: usize,
        wrong: Wrong,
    ) -> Result<Self> {
        let c = model.cfg;
        let (d, qd, kvd, hd) = (c.d_model, c.q_dim(), c.kv_dim(), c.head_dim);
        ensure!(
            hd.is_multiple_of(4) && hd <= 256 && c.rope_dim.is_multiple_of(2),
            "heads of {hd} numbers are not supported"
        );
        for (what, n) in [("model", d), ("queries", qd), ("feed-forward", c.n_ff)] {
            ensure!(n.is_multiple_of(256), "the width of the {what}, {n}, is not a multiple of 256");
        }
        let most = device.limits().max_storage_buffer_binding_size;
        let b = Maker { device: &device, queue: &queue };
        let layers: Vec<_> = (0..model.stored_layers())
            .map(|i| model.layer_weights(i).context("this kind of model is not written for a graphics processor"))
            .collect::<Result<_>>()?;

        let kernels = Kernels::new(&device, hd / 4);
        let x = b.room(ROWS * d);
        let (q, k, v) = (b.room(ROWS * qd), b.room(ROWS * kvd), b.room(ROWS * kvd));
        let (mixed, gate, up) = (b.room(ROWS * qd), b.room(ROWS * c.n_ff), b.room(ROWS * c.n_ff));
        let weights = b.room(ROWS * c.n_head * context);
        let widest = d.max(qd).max(c.n_ff);
        let acts = [b.room(ROWS * widest / 4), b.room(ROWS * widest / 256), b.room(ROWS * widest / 32)];
        let step = b.uniform(&[0; 4]);
        let half = c.rope_dim / 2;
        let mut angles = Vec::with_capacity(context * c.rope_dim);
        for pos in 0..context {
            for i in 0..half {
                let freq = f64::from(c.rope_base).powf(-((2 * i) as f64) / c.rope_dim as f64);
                let factor = model.rope_factors.as_ref().map_or(1.0, |f| f64::from(f[i]));
                let a = pos as f64 * freq / factor;
                angles.extend([a.cos() as f32, a.sin() as f32]);
            }
        }
        let angles = b.data(bytemuck::cast_slice(&angles));
        let attention = b.uniform(&[
            c.n_head as u32,
            c.n_kv_head as u32,
            hd as u32,
            context as u32,
            half as u32,
            (1.0 / (hd as f32).sqrt()).to_bits(),
            0,
            0,
        ]);
        let row = |n: usize, mode: u32| b.uniform(&[n as u32, mode, c.eps.to_bits(), 0]);
        let (normed, plain, gated, renormed) = (row(d, 1), row(qd, 0), row(c.n_ff, 2), row(d, 3));

        let cache_bytes = c.n_kv_head * context * hd * 2;
        ensure!(
            (cache_bytes as u64).max(weights.size()) <= most,
            "a conversation of {context} tokens does not fit one buffer of this device"
        );
        let cache: Vec<[Buffer; 2]> =
            (0..c.n_layer).map(|_| [b.room(cache_bytes / 4), b.room(cache_bytes / 4)]).collect();

        // The weights, once for every layer of the file.
        struct Weights {
            norms: [Buffer; 2],
            matrices: Vec<(Buffer, Buffer, bool, u32)>,
        }
        let mut stored = Vec::with_capacity(layers.len());
        for l in &layers {
            let mut matrices = Vec::with_capacity(7);
            for (i, m) in l.matrices.iter().enumerate() {
                let (words, small) = pack(m)?;
                ensure!(words.len() as u64 * 4 <= most, "a matrix does not fit one buffer of this device");
                let adds = u32::from(i == 3 || i == 6);
                let shape = b.uniform(&[(m.width / 256) as u32, m.rows as u32, adds, 0]);
                matrices.push((b.data(bytemuck::cast_slice(&words)), shape, small, m.rows as u32));
            }
            stored.push(Weights { norms: l.norms.each_ref().map(|n| b.data(bytemuck::cast_slice(n))), matrices });
            // The queue keeps what was written until it runs.
            queue.submit([]);
        }
        let between = model.between_passes().map(|n| b.data(bytemuck::cast_slice(&n)));

        let mut passes = Vec::with_capacity(c.n_layer);
        for (li, [keys, values]) in cache.iter().enumerate() {
            let w = &stored[li % stored.len()];
            let mut p = vec![];
            let quantise = |shape: &Buffer, from: &Buffer, by: &Buffer| Pass {
                kernel: |k| &k.quantise,
                group: b.group(&kernels.quantise, 1, &[shape, from, by, &acts[0], &acts[1], &acts[2]]),
                across: 1,
                tokens: 1,
                in_x: true,
            };
            let matmul = |i: usize, to: &Buffer| {
                let (data, shape, small, rows) = &w.matrices[i];
                let kernel: fn(&Kernels) -> &wgpu::ComputePipeline = if *small { |k| &k.nibbles } else { |k| &k.bytes };
                let entries = [shape, data, &acts[0], &acts[1], &acts[2], to];
                let group = b.group(kernel(&kernels), 1, &entries);
                Pass { kernel, group, across: rows.div_ceil(64), tokens: 8, in_x: false }
            };
            if let (Some(norm), true) = (&between, li > 0 && li % stored.len() == 0) {
                p.push(Pass {
                    kernel: |k| &k.renorm,
                    group: b.group(&kernels.renorm, 1, &[&renormed, &x, norm]),
                    across: 1,
                    tokens: 1,
                    in_x: true,
                });
            }
            p.push(quantise(&normed, &x, &w.norms[0]));
            p.extend([matmul(0, &q), matmul(1, &k), matmul(2, &v)]);
            p.push(Pass {
                kernel: |k| &k.rotate,
                group: b.group(&kernels.rotate, 0, &[&step, &attention, &angles, &q, &k, &v, keys, values]),
                across: 1,
                tokens: 1,
                in_x: true,
            });
            p.push(Pass {
                kernel: |k| &k.score,
                group: b.group(&kernels.score, 0, &[&step, &attention, &q, keys, &weights]),
                across: c.n_head as u32,
                tokens: 4,
                in_x: false,
            });
            p.push(Pass {
                kernel: |k| &k.mix,
                group: b.group(&kernels.mix, 0, &[&step, &attention, values, &weights, &mixed]),
                across: c.n_head as u32,
                tokens: 4,
                in_x: false,
            });
            p.push(quantise(&plain, &mixed, &w.norms[0]));
            p.push(matmul(3, &x));
            p.push(quantise(&normed, &x, &w.norms[1]));
            p.extend([matmul(4, &gate), matmul(5, &up)]);
            p.push(quantise(&gated, &gate, &up));
            p.push(matmul(6, &x));
            passes.push(p);
        }

        let shape = Shape { layers: c.n_layer, kv_heads: c.n_kv_head, position: hd * 2, context, width: d };
        let back = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("back"),
            size: (ROWS * (d * 4 + shape.layers * shape.kv_heads * 2 * shape.position)) as u64,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Ok(Self { name, device, queue, kernels, shape, step, x, cache, passes, back, wrong, holds: (0, 0) })
    }

    /// Sends the positions that the processor has filled and the device has not.
    fn sync(&mut self, kv: &KvCache, filled: usize) {
        if self.holds.0 == kv.stamp() && self.holds.1 >= filled {
            return;
        }
        let size = self.shape.position;
        for (layer, both) in self.cache.iter().enumerate() {
            for (buffer, is_k) in both.iter().zip([true, false]) {
                for head in 0..self.shape.kv_heads {
                    let at = (head * self.shape.context * size) as u64;
                    self.queue.write_buffer(buffer, at, kv.stored(is_k, layer, head, 0, filled));
                }
            }
            self.queue.submit([]);
        }
    }

    fn read(&mut self, kv: &mut KvCache, x: &mut [f32], start: usize) -> Result<()> {
        let s = &self.shape;
        let rows = x.len() / s.width;
        ensure!(rows <= ROWS && start + rows <= s.context, "{rows} tokens at {start} do not fit");
        ensure!(kv.prec() == KvPrec::F16 && kv.max_ctx() == s.context, "the cache has another form");
        self.sync(kv, start);
        let s = &self.shape;
        self.queue.write_buffer(&self.step, 0, bytemuck::cast_slice(&[rows as u32, start as u32, 0, 0]));
        self.queue.write_buffer(&self.x, 0, bytemuck::cast_slice(x));
        for layers in self.passes.chunks(LAYERS_AT_ONCE) {
            let mut work = self.device.create_command_encoder(&Default::default());
            {
                let mut pass = work.begin_compute_pass(&Default::default());
                for p in layers.iter().flatten() {
                    pass.set_pipeline((p.kernel)(&self.kernels));
                    pass.set_bind_group(0, &p.group, &[]);
                    let groups = (rows as u32).div_ceil(p.tokens);
                    let (gx, gy) = if p.in_x { (groups, 1) } else { (p.across, groups) };
                    pass.dispatch_workgroups(gx, gy, 1);
                }
            }
            self.queue.submit([work.finish()]);
        }
        // Everything comes back in one buffer: the residual stream, then keys and values of each head.
        let stream = rows * s.width * 4;
        let part = rows * s.position;
        let mut work = self.device.create_command_encoder(&Default::default());
        work.copy_buffer_to_buffer(&self.x, 0, &self.back, 0, stream as u64);
        let mut to = stream;
        for both in &self.cache {
            for buffer in both {
                for head in 0..s.kv_heads {
                    let from = (head * s.context + start) * s.position;
                    work.copy_buffer_to_buffer(buffer, from as u64, &self.back, to as u64, part as u64);
                    to += part;
                }
            }
        }
        self.queue.submit([work.finish()]);
        let (send, receive) = std::sync::mpsc::channel();
        let slice = self.back.slice(..to as u64);
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = send.send(r);
        });
        self.device.poll(wgpu::PollType::wait_indefinitely())?;
        receive.recv()??;
        {
            let view = slice.get_mapped_range()?;
            let bytes: &[u8] = &view;
            let (out, mut rest) = bytes.split_at(stream);
            let out: &[f32] = bytemuck::cast_slice(out);
            if out.iter().any(|v| !v.is_finite()) {
                drop(view);
                self.back.unmap();
                return Err(anyhow!("the device returned numbers that are not finite"));
            }
            x.copy_from_slice(out);
            for layer in 0..s.layers {
                for is_k in [true, false] {
                    for head in 0..s.kv_heads {
                        let (mine, more) = rest.split_at(part);
                        kv.stored_mut(is_k, layer, head, start, start + rows).copy_from_slice(mine);
                        rest = more;
                    }
                }
            }
        }
        self.back.unmap();
        kv.advance(start + rows);
        self.holds = (kv.stamp(), start + rows);
        Ok(())
    }
}

impl Offload for Gpu {
    fn name(&self) -> &str {
        &self.name
    }
    fn max_rows(&self) -> usize {
        ROWS
    }
    fn run(&mut self, kv: &mut KvCache, x: &mut [f32], start: usize) -> Result<(), String> {
        let result = self.read(kv, x, start);
        if let Some(e) = self.wrong.heard() {
            return Err(e);
        }
        result.map_err(|e| format!("{e:#}"))
    }
}

struct Maker<'a> {
    device: &'a wgpu::Device,
    queue: &'a wgpu::Queue,
}

impl Maker<'_> {
    /// Room for `n` numbers of 32 bits that the device writes.
    fn room(&self, n: usize) -> Buffer {
        self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (n * 4) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        })
    }
    fn data(&self, bytes: &[u8]) -> Buffer {
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: bytes.len() as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.queue.write_buffer(&buffer, 0, bytes);
        buffer
    }
    fn uniform(&self, words: &[u32]) -> Buffer {
        self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(words),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        })
    }
    /// The buffers in the order of their bindings, from `first`.
    fn group(&self, kernel: &wgpu::ComputePipeline, first: u32, buffers: &[&Buffer]) -> wgpu::BindGroup {
        let entries: Vec<_> = (first..)
            .zip(buffers)
            .map(|(binding, b)| wgpu::BindGroupEntry { binding, resource: b.as_entire_binding() })
            .collect();
        let layout = &kernel.get_bind_group_layout(0);
        self.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout, entries: &entries })
    }
}

impl Kernels {
    fn new(device: &wgpu::Device, quarter: usize) -> Self {
        let make = |label: &str, source: String| {
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            });
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(label),
                layout: None,
                module: &module,
                entry_point: Some("main"),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let matmul = |codes: &str, halves: &str, run: &str, code: &str, scale: &str| {
            MATMUL
                .replace("CODES", codes)
                .replace("HALVES", halves)
                .replace("RUN", run)
                .replace("CODE", code)
                .replace("SCALE", scale)
        };
        let scale = |a: &str, b: &str| {
            format!(
                "let ca = {a}; let cb = {b};
            s0 += ca * a0 + cb * b0;
            s1 += ca * a1 + cb * b1;"
            )
        };
        let nibbles = matmul(
            "32u",
            "4u",
            "8u",
            "let word = w[p + j * 8u + i];
                let low = word & 0x0F0F0F0Fu;
                let high = (word >> 4u) & 0x0F0F0F0Fu;",
            &scale("part(w[p + 32u + j * 2u], 0u)", "part(w[p + 33u + j * 2u], 0u)"),
        );
        let bytes = matmul(
            "64u",
            "8u",
            "4u",
            "let low = w[p + j * 8u + i];
                let high = w[p + j * 8u + i + 4u];",
            &scale("part(w[p + 64u + j], 0u)", "part(w[p + 64u + j], 8u)"),
        );
        let quantise = QUANTISE
            .replace("ACCESS", "read")
            .replace("OUTPUTS", include_str!("gpu/finish_outputs.wgsl"))
            .replace("FINISH", include_str!("gpu/finish_codes.wgsl"));
        let renorm = QUANTISE
            .replace("ACCESS", "read_write")
            .replace("OUTPUTS", "")
            .replace("FINISH", "for (var i = me; i < r.n; i += 64u) { x[base + i] *= norm * w[i]; }");
        let attention = |part: &str| ATTENTION.replace("PART", part).replace("QUARTER", &format!("{quarter}"));
        Self {
            nibbles: make("nibbles", nibbles),
            bytes: make("bytes", bytes),
            quantise: make("quantise", quantise),
            renorm: make("renorm", renorm),
            rotate: make("rotate", attention(include_str!("gpu/rotate.wgsl"))),
            score: make("score", attention(include_str!("gpu/score.wgsl"))),
            mix: make("mix", attention(include_str!("gpu/mix.wgsl"))),
        }
    }
}

/// A matrix in the form of `matmul.wgsl`. True for codes of 4 bits.
fn pack(m: &Matrix) -> Result<(Vec<u32>, bool)> {
    let word = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    let half = |b: &[u8]| f16(u16::from_le_bytes([b[0], b[1]])).to_bits();
    let blocks = m.bytes.chunks_exact(m.kind.block_bytes());
    let small = m.kind == Format::Q4_K;
    let mut out = Vec::with_capacity(blocks.len() * if small { 42 } else { 74 });
    for blk in blocks {
        match m.kind {
            Format::Q4_K | Format::Q5_K => {
                // Eight scales and eight offsets of 6 bits, as `utmp` in ggml lays them out.
                let s = &blk[4..16];
                let high = |low: u8, more: u8, at: u32| u32::from(low >> 6) << 4 | u32::from(more >> at & 15);
                let scale = |i: usize| if i < 4 { u32::from(s[i] & 63) } else { high(s[i - 4], s[i + 4], 0) };
                let offset = |i: usize| if i < 4 { u32::from(s[i + 4] & 63) } else { high(s[i], s[i + 4], 4) };
                if small {
                    out.extend(blk[16..144].as_chunks::<4>().0.iter().map(|b| word(b)));
                } else {
                    for is in 0..8 {
                        let code = |l: usize| {
                            let low = blk[48 + is / 2 * 32 + l] >> (4 * (is % 2)) & 15;
                            low | (blk[16 + l] >> is & 1) << 4
                        };
                        out.extend((0..8).map(|i| word(&[0, 1, 2, 3].map(|j| code(i * 4 + j)))));
                    }
                }
                out.extend((0..8).map(|i| (scale(i) * 0x0101) | (offset(i) << 16)));
                out.extend([half(blk), half(&blk[2..])]);
            }
            Format::Q6_K => {
                let code = |at: usize| {
                    let (c, r, l) = (at / 128, at % 128 / 32, at % 32);
                    let low = blk[c * 64 + r % 2 * 32 + l] >> (4 * (r / 2)) & 15;
                    (low | (blk[128 + c * 32 + l] >> (2 * r) & 3) << 4).wrapping_sub(32)
                };
                out.extend((0..64).map(|i| word(&[0, 1, 2, 3].map(|j| code(i * 4 + j)))));
                out.extend((0..8).map(|i| u32::from(blk[192 + 2 * i]) | u32::from(blk[193 + 2 * i]) << 8));
                out.extend([half(&blk[208..]), 0]);
            }
            other => bail!("weights in {} are not written for a graphics processor", other.label()),
        }
    }
    Ok((out, small))
}

#[cfg(test)]
mod tests {
    use super::*;
    use smiley_core::quant::{dequant_row, row_bytes};

    /// A program that the driver refuses is an error that the engine hears, and not the end of the application.
    #[test]
    fn an_error_of_the_driver_is_heard() {
        let adapter = pollster::block_on(wgpu::Instance::default().request_adapter(&Default::default()));
        let Ok(adapter) = adapter else { return eprintln!("skipped: no device") };
        let (device, _) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let wrong = Wrong::listen(&device);
        assert!(wrong.heard().is_none());
        let _ = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl("this is no program".into()),
        });
        assert!(wrong.heard().is_some());
    }

    /// The numbers that the packed form stands for are those of the format's own decoder.
    #[test]
    fn packed_weights_are_the_weights() {
        for kind in [Format::Q4_K, Format::Q5_K, Format::Q6_K] {
            let mut seed = 0x9E37_79B9_7F4A_7C15_u64;
            let mut bytes: Vec<u8> = (0..row_bytes(kind, 1024))
                .map(|_| {
                    seed ^= seed << 13;
                    seed ^= seed >> 7;
                    seed ^= seed << 17;
                    (seed >> 24) as u8
                })
                .collect();
            for blk in bytes.chunks_exact_mut(kind.block_bytes()) {
                // Plain half-precision numbers between 1/8 and 1/4 for the scales.
                for at in if kind == Format::Q6_K { vec![208] } else { vec![0, 2] } {
                    blk[at + 1] = blk[at + 1] & 0x0F | 0x30;
                }
            }
            let mut want = vec![0.0; 1024];
            dequant_row(kind, &bytes, &mut want);
            let (words, small) = pack(&Matrix { kind, width: 1024, rows: 1, bytes: &bytes }).unwrap();
            let codes = if small { 32 } else { 64 };
            for (b, blk) in words.chunks_exact(codes + 10).enumerate() {
                let (d, dmin) = (f32::from_bits(blk[codes + 8]), f32::from_bits(blk[codes + 9]));
                for i in 0..256 {
                    let code = if small {
                        blk[i / 64 * 8 + i % 32 / 4] >> (8 * (i % 4) + 4 * (i % 64 / 32)) & 15
                    } else {
                        blk[i / 4] >> (8 * (i % 4)) & 255
                    };
                    let info = blk[codes + i / 32];
                    let scale = (info >> (8 * (i % 32 / 16))) as u8 as i8;
                    let min = (info >> 16 & 255) as f32;
                    let got = d * f32::from(scale) * f32::from(code as u8 as i8) - dmin * min;
                    let want = want[b * 256 + i];
                    assert!((got - want).abs() <= 1e-5 * want.abs().max(1.0), "{} {b} {i}: {got} {want}", kind.label());
                }
            }
        }
    }
}
