//! The 3D view. The scene is drawn into the program's own colour and depth targets (with MSAA and a resolution scale),
//! then copied into the window by an egui paint callback, so the HUD and menus (egui) are drawn on top.
use crate::airports::Airports;
use crate::geo::*;
use crate::model::{self, Move, PVertex, Pose};
use crate::planes::{self, PlaneDef};
use crate::terrain::{self, Key, MeshData, Terrain, TerrainVertex, SAT_MAX_Z};
use crate::{skins, texgen};
use bytemuck::{Pod, Zeroable};
use eframe::egui_wgpu;
use eframe::egui_wgpu::wgpu;
use eframe::egui_wgpu::wgpu::util::DeviceExt;
use glam::{DMat3, DQuat, DVec3, Mat4, Vec3, Vec4};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const COLOR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const MAX_DRAWS: usize = 3000;
const MAX_SPRITES: usize = 16_000;
const MAX_RUNWAYS: usize = 36;
const RW_SEG: usize = 12;
const SHADER: &str = include_str!("shader.wgsl");

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SceneU {
    view_proj: [[f32; 4]; 4], shadow: [[[f32; 4]; 4]; 2],
    right: [f32; 4], up: [f32; 4], fwd: [f32; 4],
    sun: [f32; 4], sun_col: [f32; 4], zenith: [f32; 4], horizon: [f32; 4],
    ambient: [f32; 4], ground_amb: [f32; 4], fog: [f32; 4], moon: [f32; 4], cam: [f32; 4], layer: [f32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ObjU { model: [[f32; 4]; 4], uv_rect: [f32; 4], tint: [f32; 4], extra: [f32; 4] }

/// a soft picture that faces the viewer; misc: texture layer, 1 = adds light, turn (radians), spare
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct Sprite { pub pos: [f32; 3], pub size: f32, pub axis: [f32; 3], pub len: f32, pub col: [f32; 4], pub misc: [f32; 4] }
/// buildings, trees and so on. col: colour and glow (0 none, up to 1 lit windows, 2 and more a lamp); layer: texture layer, + 100 takes the instance's first colour, + 200 its second
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct SVertex { pub pos: [f32; 3], pub nrm: [f32; 3], pub uv: [f32; 2], pub col: [f32; 4], pub layer: f32 }
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct SInst { pub pos: [f32; 3], pub yaw: f32, pub scale: [f32; 3], pub seed: f32, pub t1: [u8; 4], pub t2: [u8; 4] }
impl Default for SInst { fn default() -> Self { SInst { pos: [0.0; 3], yaw: 0.0, scale: [1.0; 3], seed: 0.0, t1: [255; 4], t2: [255; 4] } } }

pub enum Upload { Mesh(u64, Vec<SVertex>, Vec<u32>), Inst(u64, Vec<SInst>), Drop(u64) }
/// one mesh drawn once (inst 0) or at every place of an instance list
#[derive(Clone, Copy, Debug)]
pub struct ThingDraw { pub mesh: u64, pub inst: u64, pub rot: DMat3, pub pos: DVec3, pub centre: DVec3, pub radius: f64, pub tint: [f32; 4], pub cast: bool, pub range: (u32, u32) } // centre: the middle as seen from pos; range: first place and how many (0: all)
impl ThingDraw { pub fn one(mesh: u64, rot: DMat3, pos: DVec3, radius: f64) -> ThingDraw { ThingDraw { mesh, inst: 0, rot, pos, centre: DVec3::ZERO, radius, tint: [1.0; 4], cast: true, range: (0, 0) } } }

pub struct PlaneInst { pub plane: usize, pub livery: usize, pub pos: DVec3, pub quat: DQuat, pub pose: Pose, pub blur: f32, pub own: bool, pub inside: bool, pub tint: [f32; 3], pub glow: f32 }
pub struct Sheet { pub height: f64, pub top: bool, pub col: [f32; 3], pub alpha: f32, pub drift: (f64, f64) }
pub struct Fall { pub offset: [f32; 3], pub streak: [f32; 3], pub size: f32, pub n: u32, pub col: [f32; 3], pub alpha: f32, pub snow: bool }
/// look: brightness, contrast, saturation, warmth; a: vignette, grain, glow, time; b: blackout, redout, drops on the glass, one-colour
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct Post { pub look: [f32; 4], pub a: [f32; 4], pub b: [f32; 4] }
impl Default for Post { fn default() -> Self { Post { look: [0.0, 1.0, 1.0, 0.0], a: [0.16, 0.0, 0.3, 0.0], b: [0.0; 4] } } }

pub struct SceneInput {
    pub frame: Frame,
    pub cam_pos: DVec3, pub cam_fwd: DVec3, pub cam_up: DVec3, pub fov_y: f64, pub near: f32,
    pub cam_geo: (f64, f64, f64),
    pub size: [u32; 2], pub scale: f32, pub msaa: u32,
    pub sun_local: DVec3, pub moon_local: DVec3, pub sky: Sky, pub visibility: f64, pub time: f32,
    pub snow: f32, pub wet: f32, pub ground_fog: (f32, f32), pub flash: f32, pub cirrus: (f32, f32),
    pub tiles: Vec<Key>, pub planes: Vec<PlaneInst>, pub sprites: Vec<Sprite>, pub sheets: Vec<Sheet>, pub fall: Option<Fall>,
    pub uploads: Vec<Upload>, pub things: Vec<ThingDraw>,
    pub shadow_res: u32, pub own_at: DVec3, pub own_size: f64, pub own_agl: f64,
    pub post: Post,
}

struct GpuTile { vb: wgpu::Buffer, ib: wgpu::Buffer, n: u32, centre: DVec3, radius: f64, dem: Option<Key>, sat: Key, last: u64 }
struct GpuSat { bg: wgpu::BindGroup, _tex: wgpu::Texture, last: u64 }
struct GpuMesh { vb: wgpu::Buffer, ib: wgpu::Buffer, n: u32 }
struct GpuPart { mesh: GpuMesh, kind: Move, pivot: Vec3, axis: Vec3 }
struct Skin { bg: wgpu::BindGroup, tex: Option<wgpu::Texture>, parts: Vec<GpuPart>, waiting: bool, last: u64 }
type SkinKey = (usize, usize, bool);

struct Targets { color: wgpu::TextureView, msaa_color: Option<wgpu::TextureView>, depth: wgpu::TextureView, size: [u32; 2], samples: u32, bloom: [wgpu::TextureView; 2], bloom_bg: [wgpu::BindGroup; 3], blit_bg: wgpu::BindGroup }
struct Pipes { sky: wgpu::RenderPipeline, terrain: wgpu::RenderPipeline, runway: wgpu::RenderPipeline, plane: wgpu::RenderPipeline, disc: wgpu::RenderPipeline, glass: wgpu::RenderPipeline, thing: wgpu::RenderPipeline, sprite: wgpu::RenderPipeline, sheet: wgpu::RenderPipeline, fall: wgpu::RenderPipeline, samples: u32 }
struct Shadow { views: [wgpu::TextureView; 2], bg: wgpu::BindGroup, res: u32 }

pub struct Renderer {
    terrain: Arc<Mutex<Terrain>>, airports: Arc<Airports>,
    scene_buf: wgpu::Buffer, scene_bg: wgpu::BindGroup, obj_buf: wgpu::Buffer, obj_bg: wgpu::BindGroup, stride: u64,
    sat_layout: wgpu::BindGroupLayout, sampler: wgpu::Sampler, white_bg: wgpu::BindGroup, land_bg: wgpu::BindGroup,
    shadow_layout: wgpu::BindGroupLayout, shadow_sampler: wgpu::Sampler, shadow: Shadow,
    cast_plane: wgpu::RenderPipeline, cast_thing: wgpu::RenderPipeline,
    blit_layout: wgpu::BindGroupLayout, small_layout: wgpu::BindGroupLayout, blit_sampler: wgpu::Sampler, post_buf: wgpu::Buffer,
    blit_pipe: wgpu::RenderPipeline, glow_pipes: [wgpu::RenderPipeline; 3],
    pipes: Pipes, shader: wgpu::ShaderModule, pipe_layout: wgpu::PipelineLayout,
    targets: Option<Targets>,
    tiles: HashMap<Key, GpuTile>, sats: HashMap<Key, GpuSat>,
    skins: HashMap<SkinKey, Skin>, painted: Arc<Mutex<Vec<(SkinKey, Vec<Vec<u8>>, u32)>>>,
    meshes: HashMap<u64, GpuMesh>, insts: HashMap<u64, (wgpu::Buffer, u32)>,
    rw_vb: wgpu::Buffer, rw_ib: wgpu::Buffer, sprite_buf: wgpu::Buffer,
    frame: u64, pub stats: Stats, plane_defs: Vec<PlaneDef>,
}

#[derive(Default, Clone, Copy, Debug)]
pub struct Stats { pub tiles_drawn: usize, pub triangles: usize, pub draws: usize, pub sprites: usize, pub waiting: usize }

fn buf<T: Pod>(d: &wgpu::Device, data: &[T], usage: wgpu::BufferUsages) -> wgpu::Buffer {
    d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(data), usage })
}
fn empty(d: &wgpu::Device, size: u64, usage: wgpu::BufferUsages) -> wgpu::Buffer { d.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }) }
fn mat4(m: DMat3, t: DVec3) -> [[f32; 4]; 4] {
    Mat4::from_cols(m.x_axis.as_vec3().extend(0.0), m.y_axis.as_vec3().extend(0.0), m.z_axis.as_vec3().extend(0.0), t.as_vec3().extend(1.0)).to_cols_array_2d()
}

#[derive(Clone, Copy, Debug)]
pub struct Sky { pub zenith: [f32; 3], pub horizon: [f32; 3], pub sun_col: [f32; 3], pub sun_k: f32, pub disc: f32, pub ambient: [f32; 3], pub ground_amb: [f32; 3], pub night: f32, pub stars: f32, pub cirrus: f32 }
/// sky colours for a sun this many degrees above the horizon
pub fn sky_state(el: f64) -> Sky {
    let day = smooth(-5.0, 14.0, el);
    let dusk = (1.0 - (el.abs() / 11.0)).clamp(0.0, 1.0) * smooth(-7.0, 0.0, el + 0.0).max(0.25);
    let mix3 = |a: [f64; 3], b: [f64; 3], t: f64| [lerp(a[0], b[0], t) as f32, lerp(a[1], b[1], t) as f32, lerp(a[2], b[2], t) as f32];
    let mut horizon = mix3([0.018, 0.022, 0.05], [0.52, 0.66, 0.84], day);
    let glow = mix3([0.0, 0.0, 0.0], [1.0, 0.45, 0.24], dusk * 0.85);
    for k in 0..3 { horizon[k] = horizon[k] * (1.0 - dusk as f32 * 0.3) + glow[k] * 0.46; }
    let zenith = mix3([0.003, 0.006, 0.025], [0.06, 0.2, 0.52], day);
    let sun_col = mix3([1.0, 0.3, 0.1], [1.0, 0.95, 0.85], smooth(0.0, 22.0, el));
    let sun_k = smooth(-3.0, 3.0, el) as f32;
    let mut ambient = mix3([0.012, 0.015, 0.03], [0.3, 0.38, 0.52], day);
    for k in 0..3 { ambient[k] += glow[k] * 0.12; }
    let ground_amb = [ambient[0] * 0.5 + 0.02 * day as f32, ambient[1] * 0.5 + 0.02 * day as f32, ambient[2] * 0.45];
    let night = (1.0 - smooth(-12.0, -2.0, el)) as f32;
    Sky { zenith, horizon, sun_col, sun_k, disc: 1.0, ambient, ground_amb, night, stars: night, cirrus: 0.3 }
}
impl Sky {
    /// the same sky under cloud (gray 0..1) or dust (tint)
    /// (dust colours everything it touches, so its tint counts more)
    pub fn weathered(mut self, gray: f64, tint: Option<[f32; 3]>) -> Sky {
        let g = gray.clamp(0.0, 1.0) as f32; let thick = if tint.is_some() { 2.4 } else { 1.0 }; let l = |c: [f32; 3]| c[0] * 0.3 + c[1] * 0.55 + c[2] * 0.15;
        let mix = |a: [f32; 3], b: [f32; 3], t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
        let t = tint.unwrap_or([0.97, 1.0, 1.05]);
        let day = l(self.horizon) * (1.0 - 0.45 * g);
        self.horizon = mix(self.horizon, [t[0] * day, t[1] * day, t[2] * day], (g * 1.15 * thick).min(1.0));
        let up = l(self.horizon) * 0.8; self.zenith = mix(self.zenith, [t[0] * up, t[1] * up, t[2] * up], (g * 1.25 * thick).min(1.0));
        let a = l(self.ambient) * (1.0 + 0.1 * g); self.ambient = mix(self.ambient, [t[0] * a, t[1] * a, t[2] * a], (g * thick * 0.8).min(1.0));
        self.ground_amb = mix(self.ground_amb, [self.ambient[0] * 0.55, self.ambient[1] * 0.55, self.ambient[2] * 0.55], g);
        self.disc = (1.0 - g * 1.5).max(0.0); self.sun_k *= 1.0 - (g * 1.12).min(0.93); self.stars *= (1.0 - g * 1.4).max(0.0); self.cirrus = 0.0f32.max(self.cirrus * (1.0 - g * 1.5));
        self
    }
}

/// the four side planes of what the camera sees, for leaving out what is off the screen
struct Frustum { fwd: DVec3, sides: [DVec3; 4] }
impl Frustum {
    fn new(f: Vec3, r: Vec3, u: Vec3, tx: f32, ty: f32) -> Frustum { let n = |v: Vec3| v.normalize().as_dvec3(); Frustum { fwd: f.as_dvec3(), sides: [n(f * tx - r), n(f * tx + r), n(f * ty - u), n(f * ty + u)] } }
    fn sees(&self, p: DVec3, rad: f64) -> bool { p.dot(self.fwd) > -rad && self.sides.iter().all(|s| p.dot(*s) > -rad) }
}

struct PipeDef { vs: &'static str, fs: Option<&'static str>, kind: u8, blend: Option<wgpu::BlendState>, write: bool, cmp: wgpu::CompareFunction, format: wgpu::TextureFormat, bias: f32, depth: bool }

impl Renderer {
    pub fn new(rs: &egui_wgpu::RenderState, terrain: Arc<Mutex<Terrain>>, airports: Arc<Airports>) -> Renderer {
        use wgpu::{BindGroupLayoutEntry as E, BindingType as B, ShaderStages as St};
        let (d, q) = (&rs.device, &rs.queue);
        let shader = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("flysim"), source: wgpu::ShaderSource::Wgsl(SHADER.into()) });
        let stride = (d.limits().min_uniform_buffer_offset_alignment as u64).max(256);
        let vis = St::VERTEX | St::FRAGMENT;
        let layout = |entries: &[E]| d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries });
        let uni = |binding: u32, dynamic: bool, size: usize| E { binding, visibility: vis, ty: B::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: dynamic, min_binding_size: wgpu::BufferSize::new(size as u64) }, count: None };
        let tex = |binding: u32, dim: wgpu::TextureViewDimension| E { binding, visibility: St::FRAGMENT, ty: B::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: dim, multisampled: false }, count: None };
        let smp = |binding: u32| E { binding, visibility: St::FRAGMENT, ty: B::Sampler(wgpu::SamplerBindingType::Filtering), count: None };
        let d2 = wgpu::TextureViewDimension::D2;
        let scene_l = layout(&[uni(0, false, std::mem::size_of::<SceneU>()), tex(1, wgpu::TextureViewDimension::D2Array), smp(2)]);
        let sat_layout = layout(&[tex(0, d2), smp(1)]);
        let obj_l = layout(&[uni(0, true, std::mem::size_of::<ObjU>())]);
        let shadow_layout = layout(&[E { binding: 0, visibility: St::FRAGMENT, ty: B::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false }, count: None },
            E { binding: 1, visibility: St::FRAGMENT, ty: B::Sampler(wgpu::SamplerBindingType::Comparison), count: None }]);
        let blit_layout = layout(&[tex(0, d2), smp(1), uni(2, false, std::mem::size_of::<Post>()), tex(3, d2)]);
        let small_layout = layout(&[tex(0, d2), smp(1)]);
        let pl = |l: &[Option<&wgpu::BindGroupLayout>]| d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: l, immediate_size: 0 });
        let pipe_layout = pl(&[Some(&scene_l), Some(&sat_layout), Some(&obj_l), Some(&shadow_layout)]);
        let cast_layout = pl(&[Some(&scene_l), Some(&sat_layout), Some(&obj_l)]);
        let (blit_pl, small_pl) = (pl(&[Some(&blit_layout)]), pl(&[Some(&small_layout)]));

        let linear = |repeat: bool, aniso: u16| { let m = if repeat { wgpu::AddressMode::Repeat } else { wgpu::AddressMode::ClampToEdge };
            d.create_sampler(&wgpu::SamplerDescriptor { address_mode_u: m, address_mode_v: m, mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, mipmap_filter: wgpu::MipmapFilterMode::Linear, anisotropy_clamp: aniso, ..Default::default() }) };
        let (sampler, rep, blit_sampler) = (linear(false, 8), linear(true, 8), linear(false, 1));
        let shadow_sampler = d.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, compare: Some(wgpu::CompareFunction::LessEqual), ..Default::default() });
        // the game's own textures
        let mats = texgen::all();
        let mat_tex = d.create_texture(&wgpu::TextureDescriptor { label: Some("materials"), size: wgpu::Extent3d { width: texgen::SIZE as u32, height: texgen::SIZE as u32, depth_or_array_layers: texgen::LAYERS as u32 }, mip_level_count: mats[0].len() as u32,
            sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8Unorm, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[] });
        for (l, mips) in mats.iter().enumerate() { for (m, data) in mips.iter().enumerate() {
            let s = (texgen::SIZE as u32 >> m).max(1);
            q.write_texture(wgpu::TexelCopyTextureInfo { texture: &mat_tex, mip_level: m as u32, origin: wgpu::Origin3d { x: 0, y: 0, z: l as u32 }, aspect: wgpu::TextureAspect::All }, data,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4 * s), rows_per_image: Some(s) }, wgpu::Extent3d { width: s, height: s, depth_or_array_layers: 1 });
        } }
        let mat_view = mat_tex.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });

        let ub = wgpu::BufferUsages::UNIFORM;
        let (scene_buf, obj_buf, post_buf) = (empty(d, std::mem::size_of::<SceneU>() as u64, ub), empty(d, stride * MAX_DRAWS as u64, ub), empty(d, std::mem::size_of::<Post>() as u64, ub));
        let scene_bg = d.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &scene_l, entries: &[wgpu::BindGroupEntry { binding: 0, resource: scene_buf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&mat_view) }, wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&rep) }] });
        let obj_bg = d.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &obj_l, entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &obj_buf, offset: 0, size: wgpu::BufferSize::new(std::mem::size_of::<ObjU>() as u64) }) }] });
        let white_bg = Self::make_texture(d, q, &sat_layout, &sampler, &[vec![255; 4]], 1).1;
        let land_bg = Self::make_texture(d, q, &sat_layout, &sampler, &[vec![92, 108, 80, 255]], 1).1; // a plain land colour until the first photo arrives
        let (vu, iu) = (wgpu::BufferUsages::VERTEX, wgpu::BufferUsages::INDEX);
        let rw_vb = empty(d, (std::mem::size_of::<TerrainVertex>() * MAX_RUNWAYS * (RW_SEG + 1) * 2) as u64, vu);
        let rw_ib = empty(d, (4 * MAX_RUNWAYS * RW_SEG * 6) as u64, iu);
        let sprite_buf = empty(d, (MAX_SPRITES * std::mem::size_of::<Sprite>()) as u64, vu);
        let mut insts = HashMap::new(); insts.insert(0u64, (buf(d, &[SInst::default()], vu), 1u32));
        let glow = |fs| Self::screen_pipe(d, &shader, &small_pl, fs, COLOR);
        let cast = |vs, fs, kind| Self::pipe(d, &shader, &cast_layout, 1, PipeDef { vs, fs, kind, blend: None, write: true, cmp: wgpu::CompareFunction::LessEqual, format: COLOR, bias: 1.6, depth: true }, true);
        Renderer {
            terrain, airports, scene_bg, obj_bg, stride, white_bg, land_bg,
            shadow: Self::make_shadow(d, &shadow_layout, &shadow_sampler, 1024), shadow_layout, shadow_sampler,
            cast_plane: cast("vs_cast_plane", None, 2), cast_thing: cast("vs_cast_thing", Some("fs_cast_thing"), 3),
            blit_pipe: Self::screen_pipe(d, &shader, &blit_pl, if rs.target_format.is_srgb() { "fs_blit_linear" } else { "fs_blit" }, rs.target_format), glow_pipes: [glow("fs_bright"), glow("fs_blur_x"), glow("fs_blur_y")],
            pipes: Self::make_pipes(d, &shader, &pipe_layout, 4), shader, pipe_layout, scene_buf, obj_buf, post_buf, sat_layout, sampler, blit_layout, small_layout, blit_sampler,
            targets: None, tiles: HashMap::new(), sats: HashMap::new(), skins: HashMap::new(), painted: Default::default(), meshes: HashMap::new(), insts,
            rw_vb, rw_ib, sprite_buf, frame: 0, stats: Stats::default(), plane_defs: planes::all(),
        }
    }

    fn make_shadow(d: &wgpu::Device, layout: &wgpu::BindGroupLayout, smp: &wgpu::Sampler, res: u32) -> Shadow {
        let t = d.create_texture(&wgpu::TextureDescriptor { label: Some("shadows"), size: wgpu::Extent3d { width: res, height: res, depth_or_array_layers: 2 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2,
            format: DEPTH, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[] });
        let one = |l: u32| t.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2), base_array_layer: l, array_layer_count: Some(1), ..Default::default() });
        let all = t.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
        let bg = d.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout, entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&all) }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(smp) }] });
        Shadow { views: [one(0), one(1)], bg, res }
    }
    fn screen_pipe(d: &wgpu::Device, shader: &wgpu::ShaderModule, layout: &wgpu::PipelineLayout, fs: &str, fmt: wgpu::TextureFormat) -> wgpu::RenderPipeline {
        d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(fs), layout: Some(layout), vertex: wgpu::VertexState { module: shader, entry_point: Some("vs_blit"), buffers: &[], compilation_options: Default::default() },
            primitive: wgpu::PrimitiveState::default(), depth_stencil: None, multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState { module: shader, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format: fmt, blend: None, write_mask: wgpu::ColorWrites::ALL })] }),
            multiview_mask: None, cache: None,
        })
    }
    fn pipe(d: &wgpu::Device, shader: &wgpu::ShaderModule, layout: &wgpu::PipelineLayout, samples: u32, p: PipeDef, only_depth: bool) -> wgpu::RenderPipeline {
        let (vx, ins) = (wgpu::VertexStepMode::Vertex, wgpu::VertexStepMode::Instance);
        let tv = [Some(wgpu::VertexBufferLayout { array_stride: 40, step_mode: vx, attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Float32x3, 3 => Float32x2] })];
        let pv = [Some(wgpu::VertexBufferLayout { array_stride: 48, step_mode: vx, attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x4] })];
        let sv = [Some(wgpu::VertexBufferLayout { array_stride: 52, step_mode: vx, attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x4, 4 => Float32] }),
            Some(wgpu::VertexBufferLayout { array_stride: 40, step_mode: ins, attributes: &wgpu::vertex_attr_array![5 => Float32x4, 6 => Float32x4, 7 => Unorm8x4, 8 => Unorm8x4] })];
        let qv = [Some(wgpu::VertexBufferLayout { array_stride: 64, step_mode: ins, attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32, 2 => Float32x3, 3 => Float32, 4 => Float32x4, 5 => Float32x4] })];
        let bufs: &[Option<wgpu::VertexBufferLayout>] = match p.kind { 1 => &tv, 2 => &pv, 3 => &sv, 4 => &qv, _ => &[] };
        let target = [Some(wgpu::ColorTargetState { format: p.format, blend: p.blend, write_mask: wgpu::ColorWrites::ALL })];
        d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(p.vs), layout: Some(layout),
            vertex: wgpu::VertexState { module: shader, entry_point: Some(p.vs), buffers: bufs, compilation_options: Default::default() },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList, cull_mode: None, ..Default::default() },
            depth_stencil: p.depth.then(|| wgpu::DepthStencilState { format: DEPTH, depth_write_enabled: Some(p.write), depth_compare: Some(p.cmp), stencil: Default::default(), bias: wgpu::DepthBiasState { constant: 0, slope_scale: p.bias, clamp: 0.0 } }),
            multisample: wgpu::MultisampleState { count: samples, mask: !0, alpha_to_coverage_enabled: false },
            fragment: p.fs.map(|fs| wgpu::FragmentState { module: shader, entry_point: Some(fs), compilation_options: Default::default(), targets: if only_depth { &[] } else { &target } }),
            multiview_mask: None, cache: None,
        })
    }
    fn make_pipes(d: &wgpu::Device, s: &wgpu::ShaderModule, l: &wgpu::PipelineLayout, samples: u32) -> Pipes {
        let (gt, ge) = (wgpu::CompareFunction::Greater, wgpu::CompareFunction::GreaterEqual);
        let solid = |vs, fs, kind| Self::pipe(d, s, l, samples, PipeDef { vs, fs: Some(fs), kind, blend: None, write: true, cmp: gt, format: COLOR, bias: 0.0, depth: true }, false);
        let soft = |vs, fs, kind, blend| Self::pipe(d, s, l, samples, PipeDef { vs, fs: Some(fs), kind, blend: Some(blend), write: false, cmp: gt, format: COLOR, bias: 0.0, depth: true }, false);
        let (a, pm) = (wgpu::BlendState::ALPHA_BLENDING, wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        Pipes {
            sky: Self::pipe(d, s, l, samples, PipeDef { vs: "vs_sky", fs: Some("fs_sky"), kind: 0, blend: None, write: false, cmp: ge, format: COLOR, bias: 0.0, depth: true }, false),
            terrain: solid("vs_terrain", "fs_terrain", 1), runway: solid("vs_runway", "fs_runway", 1), plane: solid("vs_plane", "fs_plane", 2), thing: solid("vs_thing", "fs_thing", 3),
            disc: soft("vs_plane", "fs_disc", 2, a), glass: soft("vs_plane", "fs_glass", 2, a), sprite: soft("vs_sprite", "fs_sprite", 4, pm), sheet: soft("vs_sheet", "fs_sheet", 0, pm), fall: soft("vs_fall", "fs_fall", 0, pm), samples,
        }
    }

    fn make_texture(d: &wgpu::Device, q: &wgpu::Queue, layout: &wgpu::BindGroupLayout, sampler: &wgpu::Sampler, mips: &[Vec<u8>], size: u32) -> (wgpu::Texture, wgpu::BindGroup) {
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
        let mk = |fmt, usage, samples, size: [u32; 2]| d.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 }, mip_level_count: 1,
            sample_count: samples, dimension: wgpu::TextureDimension::D2, format: fmt, usage, view_formats: &[] }).create_view(&Default::default());
        let (ra, tb) = (wgpu::TextureUsages::RENDER_ATTACHMENT, wgpu::TextureUsages::TEXTURE_BINDING);
        let color = mk(COLOR, ra | tb, 1, size);
        let msaa_color = (samples > 1).then(|| mk(COLOR, ra, samples, size));
        let depth = mk(DEPTH, ra, samples, size);
        let small = [(size[0] / 4).max(8), (size[1] / 4).max(8)];
        let bloom = [mk(COLOR, ra | tb, 1, small), mk(COLOR, ra | tb, 1, small)];
        let s = wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.blit_sampler) };
        let from = |v: &wgpu::TextureView| d.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &self.small_layout, entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(v) }, s.clone()] });
        let bloom_bg = [from(&color), from(&bloom[0]), from(&bloom[1])];
        let blit_bg = d.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &self.blit_layout, entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&color) }, s.clone(),
            wgpu::BindGroupEntry { binding: 2, resource: self.post_buf.as_entire_binding() }, wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&bloom[0]) }] });
        self.targets = Some(Targets { color, msaa_color, depth, size, samples, bloom, bloom_bg, blit_bg });
    }

    fn upload_tile(&mut self, d: &wgpu::Device, key: Key, m: MeshData, dem: Option<Key>, sat: Key) {
        let vb = buf::<TerrainVertex>(d, &m.verts, wgpu::BufferUsages::VERTEX);
        let ib = buf::<u32>(d, &m.idx, wgpu::BufferUsages::INDEX);
        self.tiles.insert(key, GpuTile { vb, ib, n: m.idx.len() as u32, centre: m.centre, radius: m.radius, dem, sat, last: self.frame });
    }

    /// the body and paint of a plane; the paint is made on another thread and swapped in when it is ready
    fn ensure_skin(&mut self, d: &wgpu::Device, q: &wgpu::Queue, k: SkinKey) {
        if let Some(s) = self.skins.get_mut(&k) { s.last = self.frame; return; }
        let def = self.plane_defs[k.0].clone(); let lv = skins::livery(k.0, k.1);
        let m = model::build(&def, lv);
        let parts = m.parts.iter().map(|p| GpuPart { mesh: GpuMesh { vb: buf::<PVertex>(d, &p.mesh.v, wgpu::BufferUsages::VERTEX), ib: buf(d, &p.mesh.i, wgpu::BufferUsages::INDEX), n: p.mesh.i.len() as u32 }, kind: p.kind, pivot: p.pivot, axis: p.axis }).collect();
        let c = planes::hex(lv.colors[0]).map(|v| (v * 255.0) as u8);
        let (_, bg) = Self::make_texture(d, q, &self.sat_layout, &self.sampler, &[vec![c[0], c[1], c[2], 255]], 1);
        self.skins.insert(k, Skin { bg, tex: None, parts, waiting: true, last: self.frame });
        let out = self.painted.clone();
        let _ = std::thread::Builder::new().name("paint".into()).spawn(move || {
            let size = if k.2 { 2048 } else { 1024 };
            let mips = texgen::mips(skins::paint(&def, lv, size).bytes(), size, false);
            out.lock().unwrap().push((k, mips, size as u32));
        });
    }

    pub fn prepare(&mut self, d: &wgpu::Device, q: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, inp: &mut SceneInput) {
        self.frame += 1;
        let samples = inp.msaa.max(1);
        let size = [((inp.size[0] as f32 * inp.scale) as u32).max(16), ((inp.size[1] as f32 * inp.scale) as u32).max(16)];
        if self.pipes.samples != samples { self.pipes = Self::make_pipes(d, &self.shader, &self.pipe_layout, samples); }
        self.ensure_targets(d, size, samples);
        let want = inp.shadow_res.clamp(256, 4096);
        if self.shadow.res != want { self.shadow = Self::make_shadow(d, &self.shadow_layout, &self.shadow_sampler, want); }
        let fr = &inp.frame;
        let cam_ecef = fr.to_ecef(inp.cam_pos);
        let basis = fr.basis();

        // ---- new buildings, trees and paint
        for u in inp.uploads.drain(..) { match u {
            Upload::Mesh(id, v, i) => { if !i.is_empty() { self.meshes.insert(id, GpuMesh { vb: buf(d, &v, wgpu::BufferUsages::VERTEX), ib: buf(d, &i, wgpu::BufferUsages::INDEX), n: i.len() as u32 }); } }
            Upload::Inst(id, v) => { if !v.is_empty() { self.insts.insert(id, (buf(d, &v, wgpu::BufferUsages::VERTEX), v.len() as u32)); } }
            Upload::Drop(id) => { self.meshes.remove(&id); if id != 0 { self.insts.remove(&id); } }
        } }
        for p in &inp.planes { self.ensure_skin(d, q, (p.plane, p.livery, p.own)); }
        let done = std::mem::take(&mut *self.painted.lock().unwrap());
        for (k, mips, s) in done { let (t, bg) = Self::make_texture(d, q, &self.sat_layout, &self.sampler, &mips, s); if let Some(sk) = self.skins.get_mut(&k) { sk.bg = bg; sk.tex = Some(t); sk.waiting = false; } }
        if self.skins.len() > 14 { let f = self.frame; self.skins.retain(|_, s| s.waiting || f - s.last < 600); }

        // ---- bring the ground tiles up to date
        let (mut new_builds, mut upgrades) = (0, 0);
        let mut draw: Vec<Key> = Vec::with_capacity(inp.tiles.len());
        {
            let terrain = self.terrain.clone();
            let mut t = terrain.lock().unwrap();
            for &k in &inp.tiles {
                let dk = t.best_dem(k).map(|e| e.0);
                let sat_key = t.best_sat(k).map(|e| e.0).unwrap_or(Terrain::sat_key(k));
                let have = self.tiles.get(&k).map(|g| g.dem);
                let need = have.map(|gd| gd != dk).unwrap_or(true);
                if need && ((have.is_none() && new_builds < 40) || (have.is_some() && upgrades < 6)) {
                    let dem = t.best_dem(k);
                    let m = terrain::build_mesh(k, dem, &self.airports);
                    if have.is_none() { new_builds += 1 } else { upgrades += 1 }
                    self.upload_tile(d, k, m, dk, sat_key);
                }
                if let Some(g) = self.tiles.get_mut(&k) {
                    g.last = self.frame;
                    g.sat = sat_key;
                    // the photo this tile wants (or the best coarser one) goes to the card once
                    if let Some((sk2, s)) = t.best_sat(k) {
                        if !self.sats.contains_key(&sk2) { let (tex, bg) = Self::make_texture(d, q, &self.sat_layout, &self.sampler, &s.mips, 256); self.sats.insert(sk2, GpuSat { bg, _tex: tex, last: self.frame }); }
                        if let Some(gs) = self.sats.get_mut(&sk2) { gs.last = self.frame; }
                    }
                    draw.push(k);
                }
            }
        }
        if self.tiles.len() > 600 { let f = self.frame; self.tiles.retain(|_, g| f - g.last < 240); }
        if self.sats.len() > 500 { let f = self.frame; self.sats.retain(|_, g| f - g.last < 240); }

        // ---- the camera and the light
        let (fwd, up_v) = (inp.cam_fwd.as_vec3(), inp.cam_up.as_vec3());
        let aspect = inp.size[0] as f32 / inp.size[1].max(1) as f32;
        let fov = inp.fov_y as f32;
        let proj = glam::camera::rh::proj::directx::perspective_infinite_reverse(fov, aspect, inp.near);
        let view = glam::camera::rh::view::look_to_mat4(Vec3::ZERO, fwd, up_v);
        let right = fwd.cross(up_v).normalize();
        let up_c = right.cross(fwd).normalize();
        let th = (fov * 0.5).tan();
        let fru = Frustum::new(fwd, right, up_c, th * aspect, th);
        let sky = &inp.sky;
        // the two shadow maps look along the sun's rays: a small one round the plane, a big one round the camera
        let sun = inp.sun_local;
        let sun_el = sun.y.clamp(-1.0, 1.0).asin() * RAD;
        let shade_k = (smooth(1.5, 6.0, sun_el) * sky.disc as f64) as f32 * if inp.shadow_res == 0 { 0.0 } else { 0.92 };
        let (ld, lr) = (-sun, sun.cross(if sun.y.abs() > 0.95 { DVec3::Z } else { DVec3::Y }).normalize());
        let lu = lr.cross(ld);
        let light = |c: DVec3, half: f64, front: f64, back: f64| -> Mat4 {
            let r = |a: DVec3, k: f64, off: f64| Vec4::new((a.x * k) as f32, (a.y * k) as f32, (a.z * k) as f32, (-a.dot(c) * k + off) as f32);
            Mat4::from_cols(r(lr, 1.0 / half, 0.0), r(lu, 1.0 / half, 0.0), r(ld, 1.0 / (front + back), front / (front + back)), Vec4::W).transpose()
        };
        let own = inp.own_at - inp.cam_pos; let hs = inp.own_size * 0.8 + 2.0;
        let reach = (inp.own_agl.max(0.0) / sun.y.max(0.05)).min(9000.0) + inp.own_size + 30.0;
        let far_half = 900.0; let step = far_half * 2.0 / self.shadow.res as f64;
        let ahead = inp.cam_pos + DVec3::new(inp.cam_fwd.x, 0.0, inp.cam_fwd.z).normalize_or_zero() * far_half * 0.55 - DVec3::new(0.0, (inp.cam_geo.2 - inp.own_agl).clamp(0.0, 0.0), 0.0);
        let snap = |a: DVec3| (ahead.dot(a) / step).round() * step; // whole steps, so shadows do not crawl
        let far_c = lr * snap(lr) + lu * snap(lu) + ld * ahead.dot(ld) - inp.cam_pos;
        let shadow = [light(own, hs, hs + 5.0, reach), light(far_c, far_half, 2600.0, 2600.0)];
        let near_spread = (inp.own_agl as f32 * 0.0047 / (hs as f32 * 2.0) * self.shadow.res as f32).clamp(1.0, 14.0);

        let t4 = |v: [f32; 3], w: f32| [v[0], v[1], v[2], w];
        let v4 = |v: Vec3, w: f32| [v.x, v.y, v.z, w];
        q.write_buffer(&self.scene_buf, 0, bytemuck::bytes_of(&SceneU {
            view_proj: (proj * view).to_cols_array_2d(), shadow: shadow.map(|m| m.to_cols_array_2d()),
            right: v4(right, th * aspect), up: v4(up_c, th), fwd: v4(fwd, 0.0),
            sun: v4(sun.as_vec3(), sky.sun_k), sun_col: t4(sky.sun_col, sky.disc), zenith: t4(sky.zenith, sky.stars), horizon: t4(sky.horizon, sky.cirrus),
            ambient: t4(sky.ambient, inp.flash), ground_amb: t4(sky.ground_amb, inp.wet),
            fog: [(1.0 / inp.visibility.max(80.0)) as f32 * 1.6, sky.night, inp.time, inp.snow], moon: v4(inp.moon_local.as_vec3(), shade_k), cam: [near_spread, inp.cirrus.0, inp.cirrus.1, sky.stars.max((sky.disc - 0.2).max(0.0) * 0.6)], layer: [inp.ground_fog.0, inp.ground_fog.1, 0.0, 0.0],
        }));
        q.write_buffer(&self.post_buf, 0, bytemuck::bytes_of(&inp.post));

        // ---- the list of things to draw
        let mut objs: Vec<ObjU> = Vec::with_capacity(1024);
        let mut tri = 0usize;
        let mut order: Vec<(Key, usize)> = Vec::new();
        for k in &draw {
            let g = &self.tiles[k];
            let rel = basis * (g.centre - cam_ecef);
            if !fru.sees(rel, g.radius) { continue; }
            let sk = g.sat;
            let part = |z: u8, x: u32, y: u32| { let dz = k.z.saturating_sub(z) as u32; let n = 1u32 << dz; [(k.x - (x << dz)) as f32 / n as f32, (k.y - (y << dz)) as f32 / n as f32, 1.0 / n as f32] };
            let r = part(sk.z, sk.x, sk.y);
            // where the tile lies in its level-14 square: the detail textures are laid out in those
            let e = if k.z >= SAT_MAX_Z { let a = k.ancestor(SAT_MAX_Z); part(a.z, a.x, a.y) } else { [0.0, 0.0, (1u32 << (SAT_MAX_Z - k.z)) as f32] };
            order.push((*k, objs.len()));
            objs.push(ObjU { model: mat4(basis, rel), uv_rect: [r[0], r[1], r[2], r[2]], tint: [1.0; 4], extra: [e[0], e[1], e[2], 0.0] });
            tri += g.n as usize / 3;
            if objs.len() >= 900 { break; }
        }

        // runways: strips cut in slices so they follow the curve of the ground
        let mut rw_v: Vec<TerrainVertex> = Vec::new();
        let mut rw_i: Vec<u32> = Vec::new();
        let mut rw_draw: Vec<(u32, u32, usize)> = Vec::new();
        let ident = mat4(DMat3::IDENTITY, DVec3::ZERO);
        {
            let (la, lo, _) = inp.cam_geo;
            let mut near: Vec<(f64, &crate::airports::Runway)> = self.airports.runways_near(la, lo, 45_000.0).into_iter().map(|r| (dist(la, lo, r.clat, r.clon), r)).collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (_, rw) in near.into_iter().take(MAX_RUNWAYS) {
                let (base, first) = (rw_v.len() as u32, rw_i.len() as u32);
                for s in 0..=RW_SEG {
                    let al = -rw.len / 2.0 + rw.len * s as f64 / RW_SEG as f64;
                    for cr in [-rw.width / 2.0, rw.width / 2.0] {
                        let (pla, plo) = rw.point_at(al, cr);
                        let p = fr.from_geo(pla, plo, rw.elev_at(al)) - inp.cam_pos;
                        rw_v.push(TerrainVertex { pos: [p.x as f32, p.y as f32, p.z as f32], uv: [al as f32, cr as f32], nrm: [0.0, 1.0, 0.0], misc: [0.0; 2] });
                    }
                }
                for s in 0..RW_SEG as u32 { let a = base + s * 2; rw_i.extend_from_slice(&[a, a + 1, a + 2, a + 1, a + 3, a + 2]); }
                rw_draw.push((first, rw_i.len() as u32 - first, objs.len()));
                objs.push(ObjU { model: ident, uv_rect: [if rw.grass { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0], tint: [1.0; 4], extra: [rw.len as f32, rw.width as f32, rw.code(0), rw.code(1)] });
            }
        }
        if !rw_v.is_empty() { q.write_buffer(&self.rw_vb, 0, bytemuck::cast_slice(&rw_v)); q.write_buffer(&self.rw_ib, 0, bytemuck::cast_slice(&rw_i)); }

        // buildings, trees…
        let mut things: Vec<(usize, u64, u64, bool, bool, std::ops::Range<u32>)> = Vec::new(); // object, mesh, instances, on screen, throws a shadow
        for t in &inp.things {
            if !self.meshes.contains_key(&t.mesh) || !self.insts.contains_key(&t.inst) { continue; }
            let rel = t.pos - inp.cam_pos; let mid = rel + t.centre; let see = fru.sees(mid, t.radius);
            let cast = t.cast && shade_k > 0.01 && (mid - far_c).length() < far_half * 1.5 + t.radius;
            if !see && !cast { continue; }
            if objs.len() >= MAX_DRAWS - 500 { break; }
            things.push((objs.len(), t.mesh, t.inst, see, cast, { let all = self.insts[&t.inst].1; let a = t.range.0.min(all); a..if t.range.1 == 0 { all } else { (a + t.range.1).min(all) } }));
            objs.push(ObjU { model: mat4(t.rot, rel), uv_rect: [0.0; 4], tint: t.tint, extra: [0.0, 0.0, 0.0, 1.0] });
        }

        // planes, part by part
        struct PD { obj: usize, skin: SkinKey, part: usize, kind: Move, see: bool, own: bool }
        let mut pds: Vec<PD> = vec![];
        for p in &inp.planes {
            let key = (p.plane, p.livery, p.own);
            let Some(sk) = self.skins.get(&key) else { continue };
            let rot = DMat3::from_quat(p.quat); let t = p.pos - inp.cam_pos;
            let see = fru.sees(t, self.plane_defs[p.plane].len.max(self.plane_defs[p.plane].b));
            let small = t.length() > 2500.0; // far away the small parts are not worth drawing
            for (i, part) in sk.parts.iter().enumerate() {
                let Some(ang) = model::angle(part.kind, &p.pose) else { continue };
                let hide = p.inside && matches!(part.kind, Move::Outside | Move::Glass);
                let alpha = match part.kind { Move::Prop => { if p.blur > 0.7 { continue; } 1.0 } Move::Disc => { if p.blur < 0.12 { continue; } (p.blur * p.blur).min(1.0) * if p.inside { 0.45 } else { 1.0 } } _ => p.glow };
                if small && !matches!(part.kind, Move::Fixed | Move::Outside | Move::GearLeft | Move::GearRight) { continue; }
                if objs.len() >= MAX_DRAWS - 40 { break; }
                let turn = DMat3::from_quat(DQuat::from_axis_angle(part.axis.as_dvec3().normalize(), ang as f64));
                let m = rot * turn; let pv = part.pivot.as_dvec3();
                pds.push(PD { obj: objs.len(), skin: key, part: i, kind: part.kind, see: see && !hide, own: p.own });
                objs.push(ObjU { model: mat4(m, t + rot * pv - m * pv), uv_rect: [inp.snow * 0.0, 0.0, 0.0, 0.0], tint: [p.tint[0], p.tint[1], p.tint[2], alpha], extra: [0.0, 0.0, 0.0, if p.own { 0.0 } else { 1.0 }] });
            }
        }
        // cloud layers and falling rain
        let mut sheets: Vec<(usize, f64)> = vec![];
        for s in &inp.sheets { sheets.push((objs.len(), (s.height - inp.cam_geo.2).abs())); objs.push(ObjU { model: ident, uv_rect: [(inp.cam_pos.x - s.drift.0).rem_euclid(819_000.0) as f32, (inp.cam_pos.z - s.drift.1).rem_euclid(819_000.0) as f32, 0.0, 0.0], tint: [s.col[0], s.col[1], s.col[2], s.alpha], extra: [(s.height - inp.cam_geo.2) as f32, if s.top { 1.0 } else { 0.0 }, 0.0, 0.0] }); }
        sheets.sort_by(|a, b| b.1.total_cmp(&a.1));
        let px = (2.0 * (inp.fov_y / 2.0).tan() / inp.size[1].max(1) as f64 / inp.scale.max(0.3) as f64) as f32;
        let fall = inp.fall.as_ref().map(|f| { let mut m = ident; m[0][0] = px; objs.push(ObjU { model: m, uv_rect: [f.offset[0], f.offset[1], f.offset[2], f.size], tint: [f.col[0], f.col[1], f.col[2], f.alpha], extra: [f.streak[0], f.streak[1], f.streak[2], if f.snow { 1.0 } else { 0.0 }] }); (objs.len() - 1, f.n) });
        objs.truncate(MAX_DRAWS);
        let mut bytes = vec![0u8; objs.len() * self.stride as usize];
        for (i, o) in objs.iter().enumerate() { bytes[i * self.stride as usize..i * self.stride as usize + std::mem::size_of::<ObjU>()].copy_from_slice(bytemuck::bytes_of(o)); }
        q.write_buffer(&self.obj_buf, 0, &bytes);
        // sprites from far to near
        let f3 = inp.cam_fwd.as_vec3();
        inp.sprites.retain(|s| Vec3::from(s.pos).dot(f3) > -s.size - s.len && s.col[3] > 0.003);
        inp.sprites.sort_by(|a, b| Vec3::from(b.pos).length_squared().total_cmp(&Vec3::from(a.pos).length_squared()));
        let skip = inp.sprites.len().saturating_sub(MAX_SPRITES);
        let sprites = &inp.sprites[skip..];
        if !sprites.is_empty() { q.write_buffer(&self.sprite_buf, 0, bytemuck::cast_slice(sprites)); }
        let off = |i: usize| [(i as u64 * self.stride) as u32];

        // ---- shadows
        for layer in 0..2 {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("shadow"), color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &self.shadow.views[layer], depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }), stencil_ops: None }),
                timestamp_writes: None, occlusion_query_set: None, multiview_mask: None });
            if shade_k < 0.01 { continue; }
            pass.set_bind_group(0, &self.scene_bg, &[]); pass.set_bind_group(1, &self.white_bg, &[]);
            pass.set_pipeline(&self.cast_plane);
            for pd in pds.iter().filter(|p| p.own == (layer == 0) && !matches!(p.kind, Move::Disc | Move::Glass | Move::Fan)) {
                let m = &self.skins[&pd.skin].parts[pd.part].mesh;
                pass.set_bind_group(2, &self.obj_bg, &off(pd.obj)); pass.set_vertex_buffer(0, m.vb.slice(..)); pass.set_index_buffer(m.ib.slice(..), wgpu::IndexFormat::Uint32); pass.draw_indexed(0..m.n, 0, 0..1);
            }
            if layer == 1 {
                pass.set_pipeline(&self.cast_thing);
                for (o, mesh, inst, _, cast, n) in &things { if !cast { continue; } let (m, i) = (&self.meshes[mesh], &self.insts[inst]);
                    pass.set_bind_group(2, &self.obj_bg, &off(*o)); pass.set_vertex_buffer(0, m.vb.slice(..)); pass.set_vertex_buffer(1, i.0.slice(..)); pass.set_index_buffer(m.ib.slice(..), wgpu::IndexFormat::Uint32); pass.draw_indexed(0..m.n, 0, n.clone()); }
            }
        }

        // ---- the scene
        let tg = self.targets.as_ref().unwrap();
        let (view_c, resolve) = match &tg.msaa_color { Some(m) => (m, Some(&tg.color)), None => (&tg.color, None) };
        {
            let p = &self.pipes;
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: view_c, depth_slice: None, resolve_target: resolve, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.4, g: 0.5, b: 0.7, a: 1.0 }), store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &tg.depth, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Discard }), stencil_ops: None }),
                timestamp_writes: None, occlusion_query_set: None, multiview_mask: None,
            });
            pass.set_bind_group(0, &self.scene_bg, &[]); pass.set_bind_group(1, &self.white_bg, &[]); pass.set_bind_group(2, &self.obj_bg, &[0]); pass.set_bind_group(3, &self.shadow.bg, &[]);
            // solid things near the camera first, so that what is behind them costs nothing
            for kind in [false, true] {
                pass.set_pipeline(if kind { &p.thing } else { &p.plane });
                if !kind { for pd in pds.iter().filter(|x| x.see && !matches!(x.kind, Move::Disc | Move::Glass)) {
                    let s = &self.skins[&pd.skin]; let m = &s.parts[pd.part].mesh;
                    pass.set_bind_group(1, &s.bg, &[]); pass.set_bind_group(2, &self.obj_bg, &off(pd.obj)); pass.set_vertex_buffer(0, m.vb.slice(..)); pass.set_index_buffer(m.ib.slice(..), wgpu::IndexFormat::Uint32); pass.draw_indexed(0..m.n, 0, 0..1); tri += m.n as usize / 3;
                } } else { pass.set_bind_group(1, &self.white_bg, &[]); for (o, mesh, inst, see, _, n) in &things { if !see { continue; } let (m, i) = (&self.meshes[mesh], &self.insts[inst]);
                    pass.set_bind_group(2, &self.obj_bg, &off(*o)); pass.set_vertex_buffer(0, m.vb.slice(..)); pass.set_vertex_buffer(1, i.0.slice(..)); pass.set_index_buffer(m.ib.slice(..), wgpu::IndexFormat::Uint32); pass.draw_indexed(0..m.n, 0, n.clone()); tri += (m.n * n.len() as u32) as usize / 3;
                } }
            }
            if !rw_draw.is_empty() {
                pass.set_pipeline(&p.runway); pass.set_vertex_buffer(0, self.rw_vb.slice(..)); pass.set_index_buffer(self.rw_ib.slice(..), wgpu::IndexFormat::Uint32);
                for (first, n, o) in &rw_draw { pass.set_bind_group(2, &self.obj_bg, &off(*o)); pass.draw_indexed(*first..*first + *n, 0, 0..1); }
            }
            pass.set_pipeline(&p.terrain);
            for (k, o) in &order {
                let g = &self.tiles[k];
                pass.set_bind_group(1, self.sats.get(&g.sat).map(|s| &s.bg).unwrap_or(&self.land_bg), &[]); pass.set_bind_group(2, &self.obj_bg, &off(*o));
                pass.set_vertex_buffer(0, g.vb.slice(..)); pass.set_index_buffer(g.ib.slice(..), wgpu::IndexFormat::Uint32); pass.draw_indexed(0..g.n, 0, 0..1);
            }
            pass.set_bind_group(1, &self.white_bg, &[]);
            pass.set_pipeline(&p.sky); pass.draw(0..3, 0..1);
            // see-through things, from far to near: cloud layer on the other side, clouds and lights, layer on this side, glass, rain
            for (n, (o, _)) in sheets.iter().enumerate() { if n + 1 == sheets.len() && sheets.len() > 1 { break; } pass.set_pipeline(&p.sheet); pass.set_bind_group(2, &self.obj_bg, &off(*o)); pass.draw(0..6912, 0..1); }
            if sheets.len() > 1 { let o = sheets[sheets.len() - 1].0; pass.set_pipeline(&p.sheet); pass.set_bind_group(2, &self.obj_bg, &off(o)); pass.draw(0..6912, 0..1); }
            for pd in pds.iter().filter(|x| x.see && !x.own && matches!(x.kind, Move::Disc | Move::Glass)) { Self::draw_soft(&mut pass, p, &self.skins[&pd.skin], pd.part, &self.obj_bg, off(pd.obj)); }
            if !sprites.is_empty() { pass.set_pipeline(&p.sprite); pass.set_bind_group(2, &self.obj_bg, &[0]); pass.set_vertex_buffer(0, self.sprite_buf.slice(..)); pass.draw(0..6, 0..sprites.len() as u32); }
            for k in [Move::Glass, Move::Disc] { for pd in pds.iter().filter(|x| x.see && x.own && x.kind == k) { Self::draw_soft(&mut pass, p, &self.skins[&pd.skin], pd.part, &self.obj_bg, off(pd.obj)); } }
            if let Some((o, n)) = fall { pass.set_pipeline(&p.fall); pass.set_bind_group(2, &self.obj_bg, &off(o)); pass.draw(0..n * 6, 0..1); }
        }
        // ---- the glow round bright things
        for (i, to) in [0usize, 1, 0].into_iter().enumerate() {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("glow"), color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &tg.bloom[to], depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None, multiview_mask: None });
            if inp.post.a[2] <= 0.0 { continue; }
            pass.set_pipeline(&self.glow_pipes[i]); pass.set_bind_group(0, &tg.bloom_bg[i], &[]); pass.draw(0..3, 0..1);
        }
        self.stats = Stats { tiles_drawn: order.len(), triangles: tri, draws: objs.len(), sprites: sprites.len(), waiting: self.skins.values().filter(|s| s.waiting).count() };
    }

    fn draw_soft(pass: &mut wgpu::RenderPass, p: &Pipes, s: &Skin, part: usize, obj: &wgpu::BindGroup, off: [u32; 1]) {
        let g = &s.parts[part];
        pass.set_pipeline(if g.kind == Move::Glass { &p.glass } else { &p.disc });
        pass.set_bind_group(2, obj, &off); pass.set_vertex_buffer(0, g.mesh.vb.slice(..)); pass.set_index_buffer(g.mesh.ib.slice(..), wgpu::IndexFormat::Uint32); pass.draw_indexed(0..g.mesh.n, 0, 0..1);
    }

    pub fn paint(&self, pass: &mut wgpu::RenderPass<'static>) {
        if let Some(t) = &self.targets { pass.set_pipeline(&self.blit_pipe); pass.set_bind_group(0, &t.blit_bg, &[]); pass.draw(0..3, 0..1); }
    }
}

pub struct SceneCallback { pub input: Mutex<Option<SceneInput>>, pub stats: Arc<Mutex<Stats>> }
impl egui_wgpu::CallbackTrait for SceneCallback {
    fn prepare(&self, device: &wgpu::Device, queue: &wgpu::Queue, _s: &egui_wgpu::ScreenDescriptor, enc: &mut wgpu::CommandEncoder, res: &mut egui_wgpu::CallbackResources) -> Vec<wgpu::CommandBuffer> {
        if let (Some(mut inp), Some(r)) = (self.input.lock().unwrap().take(), res.get_mut::<Renderer>()) { r.prepare(device, queue, enc, &mut inp); *self.stats.lock().unwrap() = r.stats; }
        Vec::new()
    }
    fn paint(&self, _i: egui::PaintCallbackInfo, pass: &mut wgpu::RenderPass<'static>, res: &egui_wgpu::CallbackResources) {
        if let Some(r) = res.get::<Renderer>() { r.paint(pass); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sizes_match_the_shader() {
        assert_eq!(std::mem::size_of::<SceneU>(), 64 * 3 + 16 * 13); assert_eq!(std::mem::size_of::<ObjU>(), 112);
        assert_eq!(std::mem::size_of::<Sprite>(), 64); assert_eq!(std::mem::size_of::<SVertex>(), 52); assert_eq!(std::mem::size_of::<SInst>(), 40); assert_eq!(std::mem::size_of::<PVertex>(), 48); assert_eq!(std::mem::size_of::<TerrainVertex>(), 40);
    }
    #[test]
    fn clouds_dim_the_sun() { let a = sky_state(40.0); let b = sky_state(40.0).weathered(0.7, None); assert!(b.sun_k < a.sun_k * 0.4 && b.disc < 0.05 && b.zenith[2] < b.zenith[0] * 1.4 && a.zenith[2] > a.zenith[0] * 3.0); }
    #[test]
    fn frustum() { let f = Frustum::new(Vec3::NEG_Z, Vec3::X, Vec3::Y, 1.0, 0.6); assert!(f.sees(DVec3::new(0.0, 0.0, -50.0), 1.0) && !f.sees(DVec3::new(0.0, 0.0, 50.0), 1.0) && !f.sees(DVec3::new(-100.0, 0.0, -50.0), 5.0) && f.sees(DVec3::new(-52.0, 0.0, -50.0), 5.0)); }
}
