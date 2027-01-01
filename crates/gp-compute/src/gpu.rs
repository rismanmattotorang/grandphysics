use crate::{Backend, DeviceKind, Gravity};
use anyhow::{Context, Result, ensure};
use wgpu::util::DeviceExt;

pub struct Gpu {
    name: String,
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::ComputePipeline,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniform {
    n: u32,
    g: f32,
    eps2: f32,
    pad: f32,
}

impl Gpu {
    pub fn new() -> Result<Self> {
        let instance = wgpu::Instance::default();
        let options = wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        };
        let adapter = pollster::block_on(instance.request_adapter(&options)).context("no GPU adapter")?;
        let info = adapter.get_info();
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_limits: wgpu::Limits::downlevel_defaults(),
            ..Default::default()
        }))?;
        let module = device.create_shader_module(wgpu::include_wgsl!("gravity.wgsl"));
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("gravity"),
            layout: None,
            module: &module,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });
        Ok(Gpu { name: format!("{} ({:?})", info.name, info.backend), device, queue, pipeline })
    }
}

impl Backend for Gpu {
    fn name(&self) -> String {
        self.name.clone()
    }
    fn kind(&self) -> DeviceKind {
        DeviceKind::Gpu
    }
    fn accelerations(&self, pos: &[[f32; 4]], law: &Gravity) -> Result<Vec<[f32; 4]>> {
        if pos.is_empty() {
            return Ok(vec![]);
        }
        let size = std::mem::size_of_val(pos) as u64;
        let limits = self.device.limits();
        ensure!(size <= limits.max_storage_buffer_binding_size as u64, "{} bodies do not fit this GPU", pos.len());
        let buffer = |label, contents: &[u8], usage| {
            self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage })
        };
        let uniform = Uniform { n: pos.len() as u32, g: law.g, eps2: law.softening * law.softening, pad: 0.0 };
        let uniform = buffer("law", bytemuck::bytes_of(&uniform), wgpu::BufferUsages::UNIFORM);
        let input = buffer("pos", bytemuck::cast_slice(pos), wgpu::BufferUsages::STORAGE);
        let empty = |label, usage| {
            self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let output = empty("acc", wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC);
        let read = empty("read", wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST);
        let entry = |binding, b: &wgpu::Buffer| (binding, b.clone());
        let bound = [entry(0, &uniform), entry(1, &input), entry(2, &output)];
        let entries: Vec<_> = bound
            .iter()
            .map(|(binding, b)| wgpu::BindGroupEntry { binding: *binding, resource: b.as_entire_binding() })
            .collect();
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &entries,
        });
        let mut enc = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_compute_pass(&Default::default());
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups((pos.len() as u32).div_ceil(64), 1, 1);
        }
        enc.copy_buffer_to_buffer(&output, 0, &read, 0, size);
        self.queue.submit([enc.finish()]);
        let (send, receive) = std::sync::mpsc::channel();
        read.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            let _ = send.send(r);
        });
        self.device.poll(wgpu::PollType::wait_indefinitely())?;
        receive.recv()??;
        let view = read.slice(..).get_mapped_range()?;
        Ok(bytemuck::cast_slice(&view[..]).to_vec())
    }
}
