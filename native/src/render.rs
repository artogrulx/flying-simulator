//! The 3D view. The scene is drawn into the program's own colour and depth targets (with MSAA and a resolution scale),
//! then copied into the window by an egui paint callback, so the HUD and menus (egui) are drawn on top.
use crate::airports::Airports;
use crate::geo::*;
use crate::model::{self, PVertex, PlaneMeshes};
use crate::planes::{self, PlaneDef};
use crate::terrain::{self, Key, MeshData, Terrain, TerrainVertex};
use bytemuck::{Pod, Zeroable};
use eframe::egui_wgpu;
use eframe::egui_wgpu::wgpu;
use eframe::egui_wgpu::wgpu::util::DeviceExt;
use glam::{DMat3, DQuat, DVec3, Mat4, Vec3};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const COLOR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const MAX_DRAWS: usize = 1100;
const SHADER: &str = include_str!("shader.wgsl");

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SceneU {
    view_proj: [[f32; 4]; 4],
    right: [f32; 4], up: [f32; 4], fwd: [f32; 4],
    sun: [f32; 4], sun_col: [f32; 4], zenith: [f32; 4], horizon: [f32; 4],
    ambient: [f32; 4], ground_amb: [f32; 4], fog: [f32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ObjU { model: [[f32; 4]; 4], uv_rect: [f32; 4], tint: [f32; 4], extra: [f32; 4] }

pub struct PlaneInst { pub plane: usize, pub pos: DVec3, pub quat: DQuat, pub gear: f32, pub prop_angle: f32, pub blur: f32, pub tint: [f32; 3] }

pub struct SceneInput {
    pub frame: Frame,
    pub cam_pos: DVec3, pub cam_fwd: DVec3, pub cam_up: DVec3, pub fov_y: f64,
    pub cam_geo: (f64, f64, f64),
    pub size: [u32; 2], pub scale: f32, pub msaa: u32,
    pub sun_local: DVec3, pub visibility: f64, pub time: f32,
    pub tiles: Vec<Key>,
    pub planes: Vec<PlaneInst>,
    pub shadow: Option<(DVec3, f64, f64, f32)>, // centre (local), heading rad, size, strength
}

struct GpuTile { vb: wgpu::Buffer, ib: wgpu::Buffer, n: u32, centre: DVec3, radius: f64, dem: Option<Key>, sat: Key, last: u64 }
struct GpuSat { bg: wgpu::BindGroup, _tex: wgpu::Texture, last: u64 }
struct PlaneGpu { body: (wgpu::Buffer, wgpu::Buffer, u32), gear: (wgpu::Buffer, wgpu::Buffer, u32), prop: (wgpu::Buffer, wgpu::Buffer, u32), disc: (wgpu::Buffer, wgpu::Buffer, u32), prop_at: Vec3 }

struct Targets { color: wgpu::TextureView, msaa_color: Option<wgpu::TextureView>, depth: wgpu::TextureView, size: [u32; 2], samples: u32 }

pub struct Renderer {
    terrain: Arc<Mutex<Terrain>>, airports: Arc<Airports>,
    scene_buf: wgpu::Buffer, scene_bg: wgpu::BindGroup,
    obj_buf: wgpu::Buffer, obj_bg: wgpu::BindGroup, stride: u64,
    sat_layout: wgpu::BindGroupLayout, sampler: wgpu::Sampler, white_bg: wgpu::BindGroup,
    blit_layout: wgpu::BindGroupLayout, blit_bg: Option<wgpu::BindGroup>, blit_sampler: wgpu::Sampler,
    sky_pipe: wgpu::RenderPipeline, terrain_pipe: wgpu::RenderPipeline, runway_pipe: wgpu::RenderPipeline, shadow_pipe: wgpu::RenderPipeline,
    plane_pipe: wgpu::RenderPipeline, disc_pipe: wgpu::RenderPipeline, blit_pipe: wgpu::RenderPipeline,
    pipes_samples: u32,
    shader: wgpu::ShaderModule, pipe_layout: wgpu::PipelineLayout,
    targets: Option<Targets>,
    tiles: HashMap<Key, GpuTile>, sats: HashMap<Key, GpuSat>,
    planes: Vec<PlaneGpu>, frame: u64,
    rw_vb: wgpu::Buffer, rw_ib: wgpu::Buffer,
    shadow_vb: wgpu::Buffer,
    pub stats: Stats, plane_defs: Vec<PlaneDef>,
}

#[derive(Default, Clone, Copy)]
pub struct Stats { pub tiles_drawn: usize, pub tiles_gpu: usize, pub triangles: usize }

fn buf<T: Pod>(d: &wgpu::Device, data: &[T], usage: wgpu::BufferUsages) -> wgpu::Buffer {
    d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(data), usage })
}
fn mat4(m: DMat3, t: DVec3) -> [[f32; 4]; 4] {
    Mat4::from_cols(m.x_axis.as_vec3().extend(0.0), m.y_axis.as_vec3().extend(0.0), m.z_axis.as_vec3().extend(0.0), t.as_vec3().extend(1.0)).to_cols_array_2d()
}

pub struct Sky { pub zenith: [f32; 3], pub horizon: [f32; 3], pub sun_col: [f32; 3], pub sun_k: f32, pub ambient: [f32; 3], pub ground_amb: [f32; 3], pub night: f32 }
/// sky colours for a sun this many degrees above the horizon
pub fn sky_state(el: f64) -> Sky {
    let day = smooth(-5.0, 14.0, el);
    let dusk = (1.0 - (el.abs() / 11.0)).clamp(0.0, 1.0) * smooth(-7.0, 0.0, el + 0.0).max(0.25);
    let mix3 = |a: [f64; 3], b: [f64; 3], t: f64| [lerp(a[0], b[0], t) as f32, lerp(a[1], b[1], t) as f32, lerp(a[2], b[2], t) as f32];
    let mut horizon = mix3([0.018, 0.022, 0.05], [0.52, 0.66, 0.84], day);
    let glow = mix3([0.0, 0.0, 0.0], [1.0, 0.42, 0.17], dusk * 0.85);
    for k in 0..3 { horizon[k] = horizon[k] * (1.0 - dusk as f32 * 0.4) + glow[k] * 0.8; }
    let zenith = mix3([0.003, 0.006, 0.025], [0.06, 0.2, 0.52], day);
    let sun_col = mix3([1.0, 0.3, 0.1], [1.0, 0.95, 0.85], smooth(0.0, 22.0, el));
    let sun_k = smooth(-3.0, 3.0, el) as f32;
    let mut ambient = mix3([0.012, 0.015, 0.03], [0.3, 0.38, 0.52], day);
    for k in 0..3 { ambient[k] += glow[k] * 0.12; }
    let ground_amb = [ambient[0] * 0.5 + 0.02 * day as f32, ambient[1] * 0.5 + 0.02 * day as f32, ambient[2] * 0.45];
    Sky { zenith, horizon, sun_col, sun_k, ambient, ground_amb, night: (1.0 - smooth(-12.0, -2.0, el)) as f32 }
}

impl Renderer {
    pub fn new(rs: &egui_wgpu::RenderState, terrain: Arc<Mutex<Terrain>>, airports: Arc<Airports>) -> Renderer {
        let d = &rs.device;
        let shader = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("flysim"), source: wgpu::ShaderSource::Wgsl(SHADER.into()) });
        let stride = (d.limits().min_uniform_buffer_offset_alignment as u64).max(256);
        let vis = wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT;
        let scene_l = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0, visibility: vis, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None }] });
        let sat_layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &[
            wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None },
            wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
        ] });
        let obj_l = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0, visibility: vis, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: true, min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<ObjU>() as u64) }, count: None }] });
        let blit_layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &[
            wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None },
            wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
        ] });
        let pipe_layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&scene_l), Some(&sat_layout), Some(&obj_l)], immediate_size: 0 });
        let blit_pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&blit_layout)], immediate_size: 0 });
        let scene_buf = d.create_buffer(&wgpu::BufferDescriptor { label: None, size: std::mem::size_of::<SceneU>() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let scene_bg = d.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &scene_l, entries: &[wgpu::BindGroupEntry { binding: 0, resource: scene_buf.as_entire_binding() }] });
        let obj_buf = d.create_buffer(&wgpu::BufferDescriptor { label: None, size: stride * MAX_DRAWS as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let obj_bg = d.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &obj_l, entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &obj_buf, offset: 0, size: wgpu::BufferSize::new(std::mem::size_of::<ObjU>() as u64) }) }] });
        let sampler = d.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, mipmap_filter: wgpu::MipmapFilterMode::Linear, anisotropy_clamp: 8, ..Default::default() });
        let blit_sampler = d.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        // a plain land colour until the first photo arrives
        let (white_tex, white_bg) = Self::make_sat_texture(d, &rs.queue, &sat_layout, &sampler, &[vec![92, 108, 80, 255]], 1);
        std::mem::forget(white_tex);
        let rw_vb = d.create_buffer(&wgpu::BufferDescriptor { label: None, size: 48 * 40 * 40, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let rw_ib = d.create_buffer(&wgpu::BufferDescriptor { label: None, size: 4 * 6 * 20 * 48, usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let shadow_vb = d.create_buffer(&wgpu::BufferDescriptor { label: None, size: 6 * 32, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let plane_defs = planes::all();
        let mut r = Renderer {
            terrain, airports, scene_buf, scene_bg, obj_buf, obj_bg, stride, sat_layout, sampler, white_bg, blit_layout, blit_bg: None, blit_sampler,
            sky_pipe: Self::pipe(d, &shader, &pipe_layout, "sky", 1, None, None, false, true), terrain_pipe: Self::pipe(d, &shader, &pipe_layout, "terrain", 1, None, None, false, true),
            runway_pipe: Self::pipe(d, &shader, &pipe_layout, "runway", 1, None, None, false, true), shadow_pipe: Self::pipe(d, &shader, &pipe_layout, "shadow", 1, None, None, false, true),
            plane_pipe: Self::pipe(d, &shader, &pipe_layout, "plane", 1, None, None, false, true), disc_pipe: Self::pipe(d, &shader, &pipe_layout, "disc", 1, None, None, false, true),
            blit_pipe: Self::blit_pipeline(d, &shader, &blit_pl, rs.target_format), pipes_samples: 0, shader, pipe_layout,
            targets: None, tiles: HashMap::new(), sats: HashMap::new(), planes: vec![], frame: 0, rw_vb, rw_ib, shadow_vb, stats: Stats::default(), plane_defs: plane_defs.clone(),
        };
        r.build_planes(d, &[[[0.0; 3]; 3]; 4], &plane_defs);
        r.rebuild_pipes(d, 4);
        r
    }

    fn blit_pipeline(d: &wgpu::Device, shader: &wgpu::ShaderModule, layout: &wgpu::PipelineLayout, fmt: wgpu::TextureFormat) -> wgpu::RenderPipeline {
        d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("blit"), layout: Some(layout),
            vertex: wgpu::VertexState { module: shader, entry_point: Some("vs_blit"), buffers: &[], compilation_options: Default::default() },
            primitive: wgpu::PrimitiveState::default(), depth_stencil: None, multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState { module: shader, entry_point: Some(if fmt.is_srgb() { "fs_blit_linear" } else { "fs_blit" }), compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format: fmt, blend: None, write_mask: wgpu::ColorWrites::ALL })] }),
            multiview_mask: None, cache: None,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn pipe(d: &wgpu::Device, shader: &wgpu::ShaderModule, layout: &wgpu::PipelineLayout, name: &str, samples: u32, _a: Option<()>, _b: Option<()>, _c: bool, _e: bool) -> wgpu::RenderPipeline {
        let tv = [Some(wgpu::VertexBufferLayout { array_stride: 32, step_mode: wgpu::VertexStepMode::Vertex, attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Float32x3] })];
        let pv = [Some(wgpu::VertexBufferLayout { array_stride: 40, step_mode: wgpu::VertexStepMode::Vertex, attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x4] })];
        let (vs, fs, bufs, blend, write, cmp): (&str, &str, &[Option<wgpu::VertexBufferLayout>], bool, bool, wgpu::CompareFunction) = match name {
            "sky" => ("vs_sky", "fs_sky", &[], false, false, wgpu::CompareFunction::Always),
            "terrain" => ("vs_terrain", "fs_terrain", &tv, false, true, wgpu::CompareFunction::Greater),
            "runway" => ("vs_runway", "fs_runway", &tv, false, true, wgpu::CompareFunction::Greater),
            "shadow" => ("vs_runway", "fs_shadow", &tv, true, false, wgpu::CompareFunction::Greater),
            "plane" => ("vs_plane", "fs_plane", &pv, false, true, wgpu::CompareFunction::Greater),
            _ => ("vs_plane", "fs_disc", &pv, true, false, wgpu::CompareFunction::Greater),
        };
        d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(name), layout: Some(layout),
            vertex: wgpu::VertexState { module: shader, entry_point: Some(vs), buffers: bufs, compilation_options: Default::default() },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList, cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState { format: DEPTH, depth_write_enabled: Some(write), depth_compare: Some(cmp), stencil: Default::default(), bias: Default::default() }),
            multisample: wgpu::MultisampleState { count: samples, mask: !0, alpha_to_coverage_enabled: false },
            fragment: Some(wgpu::FragmentState { module: shader, entry_point: Some(fs), compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format: COLOR, blend: if blend { Some(wgpu::BlendState::ALPHA_BLENDING) } else { None }, write_mask: wgpu::ColorWrites::ALL })] }),
            multiview_mask: None, cache: None,
        })
    }
    fn rebuild_pipes(&mut self, d: &wgpu::Device, samples: u32) {
        if self.pipes_samples == samples { return; }
        let (s, l) = (&self.shader, &self.pipe_layout);
        self.sky_pipe = Self::pipe(d, s, l, "sky", samples, None, None, false, true);
        self.terrain_pipe = Self::pipe(d, s, l, "terrain", samples, None, None, false, true);
        self.runway_pipe = Self::pipe(d, s, l, "runway", samples, None, None, false, true);
        self.shadow_pipe = Self::pipe(d, s, l, "shadow", samples, None, None, false, true);
        self.plane_pipe = Self::pipe(d, s, l, "plane", samples, None, None, false, true);
        self.disc_pipe = Self::pipe(d, s, l, "disc", samples, None, None, false, true);
        self.pipes_samples = samples;
    }

    /// (re)build the bodies of the four planes with their paint
    pub fn build_planes(&mut self, d: &wgpu::Device, paint: &[[[f32; 3]; 3]], defs: &[PlaneDef]) {
        self.planes.clear();
        for (i, def) in defs.iter().enumerate() {
            let cols = if paint[i][0] == [0.0; 3] { [planes::hex(def.model.colors[0]), planes::hex(def.model.colors[1]), planes::hex(def.model.colors[2])] } else { paint[i] };
            let wing = if def.model.wing_color.is_empty() { None } else { Some(planes::hex(def.model.wing_color)) };
            let m: PlaneMeshes = model::build(def, cols, wing);
            let up = |me: &model::Mesh| -> (wgpu::Buffer, wgpu::Buffer, u32) {
                let v = if me.v.is_empty() { vec![PVertex { pos: [0.0; 3], nrm: [0.0, 1.0, 0.0], col: [0.0; 4] }] } else { me.v.clone() };
                (buf(d, &v, wgpu::BufferUsages::VERTEX), buf(d, if me.i.is_empty() { &[0u32, 0, 0][..] } else { &me.i }, wgpu::BufferUsages::INDEX), me.i.len() as u32)
            };
            self.planes.push(PlaneGpu { body: up(&m.body), gear: up(&m.gear), prop: up(&m.prop), disc: up(&m.disc), prop_at: m.prop_at });
        }
    }

    fn make_sat_texture(d: &wgpu::Device, q: &wgpu::Queue, layout: &wgpu::BindGroupLayout, sampler: &wgpu::Sampler, mips: &[Vec<u8>], size: u32) -> (wgpu::Texture, wgpu::BindGroup) {
        let tex = d.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: 1 }, mip_level_count: mips.len() as u32,
            sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8UnormSrgb, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[] });
        for (l, data) in mips.iter().enumerate() {
            let s = (size >> l).max(1);
            q.write_texture(wgpu::TexelCopyTextureInfo { texture: &tex, mip_level: l as u32, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All }, data,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4 * s), rows_per_image: Some(s) }, wgpu::Extent3d { width: s, height: s, depth_or_array_layers: 1 });
        }
        let view = tex.create_view(&Default::default());
        let bg = d.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout, entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) }] });
        (tex, bg)
    }

    fn ensure_targets(&mut self, d: &wgpu::Device, size: [u32; 2], samples: u32) {
        if let Some(t) = &self.targets { if t.size == size && t.samples == samples { return; } }
        let mk = |fmt, usage, samples| d.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 }, mip_level_count: 1,
            sample_count: samples, dimension: wgpu::TextureDimension::D2, format: fmt, usage, view_formats: &[] });
        let color = mk(COLOR, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING, 1).create_view(&Default::default());
        let msaa_color = (samples > 1).then(|| mk(COLOR, wgpu::TextureUsages::RENDER_ATTACHMENT, samples).create_view(&Default::default()));
        let depth = mk(DEPTH, wgpu::TextureUsages::RENDER_ATTACHMENT, samples).create_view(&Default::default());
        self.blit_bg = Some(d.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &self.blit_layout, entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&color) }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.blit_sampler) }] }));
        self.targets = Some(Targets { color, msaa_color, depth, size, samples });
    }

    fn upload_tile(&mut self, d: &wgpu::Device, key: Key, m: MeshData, dem: Option<Key>, sat: Key) {
        let vb = buf::<TerrainVertex>(d, &m.verts, wgpu::BufferUsages::VERTEX);
        let ib = buf::<u32>(d, &m.idx, wgpu::BufferUsages::INDEX);
        self.tiles.insert(key, GpuTile { vb, ib, n: m.idx.len() as u32, centre: m.centre, radius: m.radius, dem, sat, last: self.frame });
    }

    pub fn prepare(&mut self, d: &wgpu::Device, q: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, inp: &SceneInput) {
        self.frame += 1;
        let samples = inp.msaa.max(1);
        let size = [((inp.size[0] as f32 * inp.scale) as u32).max(16), ((inp.size[1] as f32 * inp.scale) as u32).max(16)];
        self.rebuild_pipes(d, samples);
        self.ensure_targets(d, size, samples);
        let fr = &inp.frame;
        let cam_ecef = fr.to_ecef(inp.cam_pos);
        let basis = fr.basis();

        // ---- bring the ground tiles up to date
        let mut new_builds = 0;
        let mut upgrades = 0;
        let mut draw: Vec<Key> = Vec::with_capacity(inp.tiles.len());
        {
            let terrain = self.terrain.clone();
            let mut t = terrain.lock().unwrap();
            for &k in &inp.tiles {
                let dk = t.best_dem(k).map(|e| e.0);
                let sk = t.best_sat(k).map(|e| e.0);
                let have = self.tiles.get(&k).map(|g| (g.dem, g.sat));
                let sat_key = sk.unwrap_or(Terrain::sat_key(k));
                let need = match have { None => true, Some((gd, _)) => gd != dk };
                if need && ((have.is_none() && new_builds < 40) || (have.is_some() && upgrades < 6)) {
                    let dem = t.best_dem(k);
                    let m = terrain::build_mesh(k, dem.clone(), &self.airports);
                    if have.is_none() { new_builds += 1 } else { upgrades += 1 }
                    drop(dem);
                    self.upload_tile(d, k, m, dk, sat_key);
                }
                if let Some(g) = self.tiles.get_mut(&k) {
                    g.last = self.frame;
                    g.sat = sat_key;
                    // the photo this tile wants (or the best coarser one) goes to the card once
                    if let Some((sk2, s)) = t.best_sat(k) {
                        if !self.sats.contains_key(&sk2) {
                            let (tex, bg) = Self::make_sat_texture(d, q, &self.sat_layout, &self.sampler, &s.mips, 256);
                            self.sats.insert(sk2, GpuSat { bg, _tex: tex, last: self.frame });
                        }
                        if let Some(gs) = self.sats.get_mut(&sk2) { gs.last = self.frame; }
                    }
                    draw.push(k);
                }
            }
        }
        if self.tiles.len() > 600 { let f = self.frame; self.tiles.retain(|_, g| f - g.last < 240); }
        if self.sats.len() > 500 { let f = self.frame; self.sats.retain(|_, g| f - g.last < 240); }

        // ---- the camera
        let fwd = inp.cam_fwd.as_vec3();
        let up_v = inp.cam_up.as_vec3();
        let aspect = inp.size[0] as f32 / inp.size[1].max(1) as f32;
        let fov = inp.fov_y as f32;
        let near = 0.4;
        let proj = glam::camera::rh::proj::directx::perspective_infinite_reverse(fov, aspect, near);
        let view = glam::camera::rh::view::look_to_mat4(Vec3::ZERO, fwd, up_v);
        let right = fwd.cross(up_v).normalize();
        let sky = sky_state(inp.sun_local.y.clamp(-1.0, 1.0).asin() * RAD);
        let t4 = |v: [f32; 3], w: f32| [v[0], v[1], v[2], w];
        let th = (fov * 0.5).tan();
        let scene = SceneU {
            view_proj: (proj * view).to_cols_array_2d(),
            right: [right.x, right.y, right.z, th * aspect], up: [up_v.x, up_v.y, up_v.z, th], fwd: [fwd.x, fwd.y, fwd.z, 0.0],
            sun: [inp.sun_local.x as f32, inp.sun_local.y as f32, inp.sun_local.z as f32, sky.sun_k], sun_col: t4(sky.sun_col, 1.0),
            zenith: t4(sky.zenith, 0.0), horizon: t4(sky.horizon, 0.0), ambient: t4(sky.ambient, 0.0), ground_amb: t4(sky.ground_amb, 0.0),
            fog: [(1.0 / inp.visibility.max(1000.0)) as f32 * 1.6, sky.night, inp.time, 0.0],
        };
        q.write_buffer(&self.scene_buf, 0, bytemuck::bytes_of(&scene));

        // ---- the list of things to draw
        let mut objs: Vec<ObjU> = Vec::with_capacity(MAX_DRAWS);
        let mut order: Vec<Key> = Vec::new();
        let mut tri = 0usize;
        for k in &draw {
            let g = &self.tiles[k];
            let rel = basis * (g.centre - cam_ecef);
            // behind the camera, or too far to the side to matter
            let dist = rel.length();
            if rel.dot(inp.cam_fwd) < -g.radius { continue; }
            let _ = dist;
            let sk = g.sat;
            let (sx, sy, sc) = { let dz = k.z.saturating_sub(sk.z) as u32; let n = 1u32 << dz; ((k.x - (sk.x << dz)) as f32 / n as f32, (k.y - (sk.y << dz)) as f32 / n as f32, 1.0 / n as f32) };
            objs.push(ObjU { model: mat4(basis, rel), uv_rect: [sx, sy, sc, sc], tint: [1.0; 4], extra: [0.0; 4] });
            order.push(*k);
            tri += g.n as usize / 3;
            if objs.len() >= MAX_DRAWS - 80 { break; }
        }
        let n_terrain = objs.len();

        // runways: flat quads cut in slices so they follow the curve of the ground
        let mut rw_v: Vec<TerrainVertex> = Vec::new();
        let mut rw_i: Vec<u32> = Vec::new();
        let mut rw_draw: Vec<(u32, u32, [f32; 4])> = Vec::new();
        {
            let (la, lo, _) = inp.cam_geo;
            let mut near: Vec<&crate::airports::Runway> = self.airports.runways_near(la, lo, 45_000.0);
            near.sort_by(|a, b| dist(la, lo, a.clat, a.clon).partial_cmp(&dist(la, lo, b.clat, b.clon)).unwrap());
            for rw in near.into_iter().take(36) {
                const SEG: usize = 12;
                let base = rw_v.len() as u32;
                let first = rw_i.len() as u32;
                for s in 0..=SEG {
                    let al = -rw.len / 2.0 + rw.len * s as f64 / SEG as f64;
                    for cr in [-rw.width / 2.0, rw.width / 2.0] {
                        let (pla, plo) = rw.point_at(al, cr);
                        let p = fr.from_geo(pla, plo, rw.elev_at(al)) - inp.cam_pos;
                        rw_v.push(TerrainVertex { pos: [p.x as f32, p.y as f32, p.z as f32], uv: [al as f32, cr as f32], nrm: [0.0, 1.0, 0.0] });
                    }
                }
                for s in 0..SEG as u32 {
                    let a = base + s * 2;
                    rw_i.extend_from_slice(&[a, a + 1, a + 2, a + 1, a + 3, a + 2]);
                }
                rw_draw.push((first, rw_i.len() as u32 - first, [rw.len as f32, rw.width as f32, 0.0, 0.0]));
            }
        }
        let ident = mat4(DMat3::IDENTITY, DVec3::ZERO);
        for (_, _, e) in &rw_draw { objs.push(ObjU { model: ident, uv_rect: [0.0; 4], tint: [1.0; 4], extra: *e }); }
        if !rw_v.is_empty() && rw_v.len() * 32 <= 48 * 40 * 40 {
            q.write_buffer(&self.rw_vb, 0, bytemuck::cast_slice(&rw_v));
            q.write_buffer(&self.rw_ib, 0, bytemuck::cast_slice(&rw_i));
        } else { rw_draw.clear(); }
        let shadow_idx = objs.len();
        let mut has_shadow = false;
        if let Some((c, hdg, size, k)) = inp.shadow {
            let (s, co) = (hdg.sin(), hdg.cos());
            let (f, r) = (DVec3::new(s, 0.0, -co), DVec3::new(co, 0.0, s));
            let pts = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)];
            let vs: Vec<TerrainVertex> = pts.iter().map(|&(a, b)| {
                let p = c - inp.cam_pos + r * (a * size) + f * (b * size * 0.8);
                TerrainVertex { pos: [p.x as f32, p.y as f32, p.z as f32], uv: [a as f32, b as f32], nrm: [0.0, 1.0, 0.0] }
            }).collect();
            let tris = [vs[0], vs[1], vs[2], vs[1], vs[3], vs[2]];
            q.write_buffer(&self.shadow_vb, 0, bytemuck::cast_slice(&tris));
            objs.push(ObjU { model: ident, uv_rect: [0.0; 4], tint: [1.0, 1.0, 1.0, k], extra: [0.0; 4] });
            has_shadow = true;
        }
        let plane_idx = objs.len();
        struct PD { which: u8, obj: usize, plane: usize }
        let mut pds: Vec<PD> = vec![];
        for p in &inp.planes {
            let g = &self.planes[p.plane];
            let rot = DMat3::from_quat(p.quat);
            let t = p.pos - inp.cam_pos;
            let tint = [p.tint[0], p.tint[1], p.tint[2], 1.0];
            let o = |m: [[f32; 4]; 4], a: f32| ObjU { model: m, uv_rect: [0.0; 4], tint: [tint[0], tint[1], tint[2], a], extra: [0.0; 4] };
            pds.push(PD { which: 0, obj: objs.len(), plane: p.plane }); objs.push(o(mat4(rot, t), 1.0));
            if p.gear > 0.5 { pds.push(PD { which: 1, obj: objs.len(), plane: p.plane }); objs.push(o(mat4(rot, t), 1.0)); }
            if g.prop.2 > 0 {
                let at = rot * g.prop_at.as_dvec3() + t;
                let spin = DMat3::from_rotation_z(p.prop_angle as f64);
                let m = rot * spin;
                if p.blur < 0.7 { pds.push(PD { which: 2, obj: objs.len(), plane: p.plane }); objs.push(o(mat4(m, at), 1.0)); }
                if p.blur > 0.12 { pds.push(PD { which: 3, obj: objs.len(), plane: p.plane }); objs.push(o(mat4(rot, at), (p.blur * p.blur).min(1.0))); }
            }
        }
        let _ = plane_idx;
        objs.truncate(MAX_DRAWS);
        let mut bytes = vec![0u8; objs.len() * self.stride as usize];
        for (i, o) in objs.iter().enumerate() { bytes[i * self.stride as usize..i * self.stride as usize + std::mem::size_of::<ObjU>()].copy_from_slice(bytemuck::bytes_of(o)); }
        q.write_buffer(&self.obj_buf, 0, &bytes);

        // ---- the pass
        let tg = self.targets.as_ref().unwrap();
        let (view_c, resolve) = match &tg.msaa_color { Some(m) => (m, Some(&tg.color)), None => (&tg.color, None) };
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("scene"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: view_c, depth_slice: None, resolve_target: resolve,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.4, g: 0.5, b: 0.7, a: 1.0 }), store: wgpu::StoreOp::Store } })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &tg.depth, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Discard }), stencil_ops: None }),
            timestamp_writes: None, occlusion_query_set: None, multiview_mask: None,
        });
        pass.set_bind_group(0, &self.scene_bg, &[]);
        pass.set_bind_group(1, &self.white_bg, &[]);
        pass.set_bind_group(2, &self.obj_bg, &[0]);
        pass.set_pipeline(&self.sky_pipe);
        pass.draw(0..3, 0..1);
        pass.set_pipeline(&self.terrain_pipe);
        for (i, k) in order.iter().enumerate() {
            let g = &self.tiles[k];
            let bg = self.sats.get(&g.sat).map(|s| &s.bg).unwrap_or(&self.white_bg);
            pass.set_bind_group(1, bg, &[]);
            pass.set_bind_group(2, &self.obj_bg, &[(i as u64 * self.stride) as u32]);
            pass.set_vertex_buffer(0, g.vb.slice(..));
            pass.set_index_buffer(g.ib.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..g.n, 0, 0..1);
        }
        pass.set_bind_group(1, &self.white_bg, &[]);
        if !rw_draw.is_empty() {
            pass.set_pipeline(&self.runway_pipe);
            pass.set_vertex_buffer(0, self.rw_vb.slice(..));
            pass.set_index_buffer(self.rw_ib.slice(..), wgpu::IndexFormat::Uint32);
            for (i, (first, n, _)) in rw_draw.iter().enumerate() {
                pass.set_bind_group(2, &self.obj_bg, &[((n_terrain + i) as u64 * self.stride) as u32]);
                pass.draw_indexed(*first..*first + *n, 0, 0..1);
            }
        }
        if has_shadow {
            pass.set_pipeline(&self.shadow_pipe);
            pass.set_vertex_buffer(0, self.shadow_vb.slice(..));
            pass.set_bind_group(2, &self.obj_bg, &[(shadow_idx as u64 * self.stride) as u32]);
            pass.draw(0..6, 0..1);
        }
        for pass_kind in [(0u8, true), (1, true), (2, true), (3, false)] {
            pass.set_pipeline(if pass_kind.1 { &self.plane_pipe } else { &self.disc_pipe });
            for pd in pds.iter().filter(|p| p.which == pass_kind.0 || (pass_kind.0 == 2 && p.which == 2)) {
                if pd.obj >= MAX_DRAWS { continue; }
                let g = &self.planes[pd.plane];
                let (vb, ib, n) = match pd.which { 0 => &g.body, 1 => &g.gear, 2 => &g.prop, _ => &g.disc };
                if *n == 0 { continue; }
                pass.set_bind_group(2, &self.obj_bg, &[(pd.obj as u64 * self.stride) as u32]);
                pass.set_vertex_buffer(0, vb.slice(..));
                pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..*n, 0, 0..1);
                tri += *n as usize / 3;
            }
        }
        drop(pass);
        self.stats = Stats { tiles_drawn: order.len(), tiles_gpu: self.tiles.len(), triangles: tri };
    }

    pub fn paint(&self, pass: &mut wgpu::RenderPass<'static>) {
        if let Some(bg) = &self.blit_bg {
            pass.set_pipeline(&self.blit_pipe);
            pass.set_bind_group(0, bg, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

pub struct SceneCallback { pub input: Mutex<Option<SceneInput>> }
impl egui_wgpu::CallbackTrait for SceneCallback {
    fn prepare(&self, device: &wgpu::Device, queue: &wgpu::Queue, _s: &egui_wgpu::ScreenDescriptor, enc: &mut wgpu::CommandEncoder, res: &mut egui_wgpu::CallbackResources) -> Vec<wgpu::CommandBuffer> {
        if let (Some(inp), Some(r)) = (self.input.lock().unwrap().take(), res.get_mut::<Renderer>()) { r.prepare(device, queue, enc, &inp); }
        Vec::new()
    }
    fn paint(&self, _i: egui::PaintCallbackInfo, pass: &mut wgpu::RenderPass<'static>, res: &egui_wgpu::CallbackResources) {
        if let Some(r) = res.get::<Renderer>() { r.paint(pass); }
    }
}
