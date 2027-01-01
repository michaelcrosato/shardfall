//! The frame renderer: shadow pass -> MSAA scene pass (HDR color + normal/group + depth)
//! -> composite (outlines, tonemap) into any target view.

use std::collections::HashMap;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use wgpu::util::DeviceExt;

use crate::mesh::{MeshData, MeshKey, Vertex};
use crate::scene::{Scene, Tonemap};

pub const HDR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
pub const NORMAL_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
pub const SHADOW_SIZE: u32 = 2048;
pub const SAMPLES: u32 = 4;
const MAX_POINT_LIGHTS: usize = 64;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    view_proj: [[f32; 4]; 4],
    inv_view_proj: [[f32; 4]; 4],
    light_view_proj: [[f32; 4]; 4],
    eye: [f32; 4],
    forward: [f32; 4],
    sun_dir: [f32; 4],
    sun_color: [f32; 4],
    sky_color: [f32; 4],
    ground_color: [f32; 4],
    cut: [f32; 4],
    cut2: [f32; 4],
    params: [f32; 4],
    style: [f32; 4],
    viewport: [f32; 4],
    fog: [f32; 4],
    fog2: [f32; 4],
    cut3: [f32; 4],
    wind: [f32; 4],
    push: [f32; 4],
    horizon: [f32; 4],
    sky_top: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuPointLight {
    pos_radius: [f32; 4],
    color: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuMeshInstance {
    model: [[f32; 4]; 4],
    color: [f32; 4],
    /// style, flags, group, material (slot | seed << 12).
    params: [u32; 4],
    /// xyz: half extents for materials (0 = from the columns).
    ext: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuSdfInstance {
    a: [f32; 4],
    b: [f32; 4],
    color: [f32; 4],
    params: [u32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuGlyph {
    corner: [f32; 4],
    ax: [f32; 4],
    ay: [f32; 4],
    uv: [f32; 4],
    color: [f32; 4],
    params: [u32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PostUniform {
    inv_proj: [[f32; 4]; 4],
    view: [[f32; 4]; 4],
    gi: [f32; 4],
    outline_color: [f32; 4],
    outline: [f32; 4],
    tone: [f32; 4],
    misc: [f32; 4],
    fwd: [f32; 4],
    filt: [[f32; 4]; 9],
    // Hazy air: unprojecting to world space, the sun's shadow map and the lights.
    inv_view: [[f32; 4]; 4],
    light_vp: [[f32; 4]; 4],
    sun_dir: [f32; 4],
    sun_color: [f32; 4],
    sky: [f32; 4],
    air: [f32; 4],
    air2: [f32; 4],
}

struct GpuMesh {
    vbuf: wgpu::Buffer,
    ibuf: wgpu::Buffer,
    index_count: u32,
    /// The sphere round its vertices.
    sphere: (Vec3, f32),
    /// Frame counter when last used (custom meshes are evicted when unused).
    last_used: u64,
}

struct FrameTargets {
    size: (u32, u32),
    hdr_ms: wgpu::TextureView,
    hdr: wgpu::TextureView,
    normal_ms: wgpu::TextureView,
    depth_ms: wgpu::TextureView,
    post_bg: wgpu::BindGroup,
}

/// A growable GPU buffer.
pub(crate) struct DynBuffer {
    pub(crate) buf: wgpu::Buffer,
    cap: u64,
    usage: wgpu::BufferUsages,
    label: &'static str,
}

impl DynBuffer {
    pub(crate) fn new(device: &wgpu::Device, label: &'static str, usage: wgpu::BufferUsages, cap: u64) -> Self {
        let usage = usage | wgpu::BufferUsages::COPY_DST;
        let buf =
            device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: cap, usage, mapped_at_creation: false });
        Self { buf, cap, usage, label }
    }
    /// Uploads `data`; returns true if the buffer was reallocated.
    pub(crate) fn write(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, data: &[u8]) -> bool {
        let mut grew = false;
        if data.len() as u64 > self.cap {
            self.cap = (data.len() as u64).next_power_of_two();
            self.buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(self.label),
                size: self.cap,
                usage: self.usage,
                mapped_at_creation: false,
            });
            grew = true;
        }
        if !data.is_empty() {
            queue.write_buffer(&self.buf, 0, data);
        }
        grew
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct RenderStats {
    pub mesh_instances: usize,
    pub sdf_instances: usize,
    pub glyphs: usize,
    pub draw_calls: usize,
    pub meshes_loaded: usize,
    /// Particle slots in use (alive or recently dead).
    pub particles: usize,
    /// Instanced mesh draws plus dynamic meshes (the main pass).
    pub batches: usize,
    /// Triangles drawn by the main pass: instances times their mesh, plus dynamic meshes.
    pub triangles: usize,
    /// GPU bytes of every loaded mesh (vertices and indices).
    pub mesh_bytes: usize,
    /// Loaded `MeshKey::Custom` meshes.
    pub custom_meshes: usize,
    /// Point lights in this frame (after the nearest-lights limit).
    pub lights: usize,
    /// Procedural material rows in the scene's table (besides row 0, none).
    pub materials: usize,
    /// Mesh and SDF instances in the scene that this frame didn't need (out of the picture).
    pub culled: usize,
    /// Depth passes drawn for shadows (the sun's, and the faces of shadow-casting lights where
    /// something moved; the other faces keep last frame's).
    pub shadow_passes: usize,
}

/// A part of a target: x, y, width and height in pixels.
pub type Part = [u32; 4];

/// Where the pictures of so many players go in one of `size`, the first at the top left: two side by side (one over the
/// other where that is taller than wide), three and four in quarters.
pub fn parts(players: usize, size: (u32, u32)) -> Vec<Part> {
    let (w, h) = size;
    let (columns, rows) = match players {
        0 | 1 => (1, 1),
        2 if w >= h => (2, 1),
        2 => (1, 2),
        _ => (2, 2),
    };
    let (pw, ph) = ((w / columns).max(1), (h / rows).max(1));
    (0..players.clamp(1, 4) as u32).map(|i| [i % columns * pw, i / columns * ph, pw, ph]).collect()
}

pub struct Renderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    meshes: HashMap<MeshKey, GpuMesh>,
    globals_buf: wgpu::Buffer,
    shadow_globals_buf: wgpu::Buffer,
    lights: DynBuffer,
    globals_layout: wgpu::BindGroupLayout,
    globals_bg: wgpu::BindGroup,
    shadow_bg: wgpu::BindGroup,
    shadow_view: wgpu::TextureView,
    shadow_sampler: wgpu::Sampler,
    mesh_pipeline: wgpu::RenderPipeline,
    sdf_pipeline: wgpu::RenderPipeline,
    sky_pipeline: wgpu::RenderPipeline,
    mesh_shadow_pipeline: wgpu::RenderPipeline,
    sdf_shadow_pipeline: wgpu::RenderPipeline,
    post_layout: wgpu::BindGroupLayout,
    post_pipeline_layout: wgpu::PipelineLayout,
    post_shader: wgpu::ShaderModule,
    post_pipelines: HashMap<wgpu::TextureFormat, wgpu::RenderPipeline>,
    post_buf: wgpu::Buffer,
    targets: Option<FrameTargets>,
    mesh_instances: DynBuffer,
    sdf_instances: DynBuffer,
    text_pipeline: wgpu::RenderPipeline,
    text_bg: wgpu::BindGroup,
    text_instances: DynBuffer,
    atlas: crate::text::FontAtlas,
    dyn_vertices: DynBuffer,
    dyn_indices: DynBuffer,
    bloom: crate::fx::Bloom,
    distort: crate::fx::Distort,
    particles: crate::fx::Particles,
    lin_sampler: wgpu::Sampler,
    point_shadows: crate::shadows::PointShadows,
    light_walls: wgpu::Buffer,
    rounds: crate::walls::Rounds,
    upscale: crate::upscale::Upscale,
    frame: u64,
    pub stats: RenderStats,
    /// The scene is drawn at this fraction of the target's size and stretched over it
    /// (phones: a fraction of their device pixels). 1 = full resolution.
    pub render_scale: f32,
    /// Point lights that may cast shadows (each costs six depth passes), at most
    /// `shadows::MAX_SHADOW_LIGHTS`.
    pub max_shadow_lights: usize,
    /// The procedural material table (group 1, binding 2 of the mesh and SDF pipelines).
    materials: MaterialBuffer,
    /// Draw everything, what is out of the picture too (to compare: the picture is the same).
    pub draw_all: bool,
    /// What each point-shadow face was last drawn from (`face_print`).
    face_prints: Vec<u64>,
}

/// One mesh or SDF instance and the passes that draw it: bit 0 the scene, bit 1 the sun's
/// shadow map, then six bits per shadow-casting light, one per face.
#[derive(Clone, Copy)]
struct Pick {
    index: u32,
    /// Its mesh, in this frame's list (0 for SDFs).
    slot: u32,
    passes: u32,
}

const IN_SCENE: u32 = 1;
const IN_SUN: u32 = 2;
/// The scene, the sun and every face of every shadow-casting light.
const PASSES: usize = 2 + crate::shadows::MAX_SHADOW_LIGHTS * 6;

/// Mixes words into a running fingerprint (FNV-1a over 32-bit words).
fn mix(mut h: u64, words: &[u32]) -> u64 {
    for w in words {
        h = (h ^ *w as u64).wrapping_mul(0x0100_0000_01b3);
        h ^= h >> 29;
    }
    h
}

/// A light's faces this frame: where it is, how far it reaches and each face's frustum.
struct Caster {
    pos: Vec3,
    radius: f32,
    faces: [crate::cull::Frustum; 6],
}

impl Caster {
    /// The faces a sphere can shade, as `Pick::passes` bits for the light in `slot`.
    fn bits(&self, slot: usize, center: Vec3, radius: f32) -> u32 {
        if center.distance_squared(self.pos) > (self.radius + radius) * (self.radius + radius) {
            return 0;
        }
        self.faces.iter().enumerate().filter(|(_, f)| f.sees(center, radius)).fold(0, |b, (f, _)| b | 4 << (slot * 6 + f))
    }
}

/// The scene shader: the material library in front of scene.wgsl (it reads the globals that
/// scene.wgsl declares). `examples/dump_wgsl.rs` writes it out for `scripts/check-wgsl.sh`.
pub const SCENE_WGSL: &str = concat!(include_str!("shaders/materials.wgsl"), include_str!("shaders/scene.wgsl"));

/// Every WGSL module the renderer compiles, by name, exactly as compiled.
pub const WGSL_MODULES: &[(&str, &str)] = &[
    ("scene", SCENE_WGSL),
    ("post", include_str!("shaders/post.wgsl")),
    ("bloom", include_str!("shaders/bloom.wgsl")),
    ("distort", include_str!("shaders/distort.wgsl")),
    ("particle_update", include_str!("shaders/particle_update.wgsl")),
    ("particle_draw", include_str!("shaders/particle_draw.wgsl")),
    ("upscale", crate::upscale::SHADER),
];

/// Rows the material buffer starts with; it grows to the next power of two.
const MATERIAL_ROWS: usize = 16;

/// The material storage buffer and its bind group, re-uploaded when the scene's
/// `materials_version` changes.
struct MaterialBuffer {
    layout: wgpu::BindGroupLayout,
    buf: wgpu::Buffer,
    bg: wgpu::BindGroup,
    rows: usize,
    version: Option<u64>,
    /// Rows in the scene's table (instances naming a row past it draw plain).
    len: usize,
}

impl MaterialBuffer {
    fn new(device: &wgpu::Device) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("materials"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let (buf, bg) = Self::alloc(device, &layout, MATERIAL_ROWS);
        Self { layout, buf, bg, rows: MATERIAL_ROWS, version: None, len: 0 }
    }

    fn alloc(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, rows: usize) -> (wgpu::Buffer, wgpu::BindGroup) {
        let buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("materials"),
            size: (rows * std::mem::size_of::<crate::scene::GpuMaterial>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("materials"),
            layout,
            entries: &[wgpu::BindGroupEntry { binding: 2, resource: buf.as_entire_binding() }],
        });
        (buf, bg)
    }

    fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, scene: &Scene) {
        if self.version == Some(scene.materials_version) {
            return;
        }
        let table = scene.materials.as_slice();
        if table.len() > self.rows {
            self.rows = table.len().next_power_of_two();
            (self.buf, self.bg) = Self::alloc(device, &self.layout, self.rows);
        }
        if !table.is_empty() {
            queue.write_buffer(&self.buf, 0, bytemuck::cast_slice(table));
        }
        self.len = table.len();
        self.version = Some(scene.materials_version);
    }

    /// An instance's material word, or 0 when it names a row the table doesn't have.
    fn param(&self, material: u32) -> u32 {
        if (material & (crate::scene::MATERIAL_SLOTS - 1)) as usize >= self.len { 0 } else { material }
    }
}

fn vertex_layouts() -> [wgpu::VertexBufferLayout<'static>; 2] {
    const VERT: [wgpu::VertexAttribute; 4] =
        wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 9 => Float32x4];
    const INST: [wgpu::VertexAttribute; 7] = wgpu::vertex_attr_array![
        3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Uint32x4, 10 => Float32x4
    ];
    [
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &VERT,
        },
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<GpuMeshInstance>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &INST,
        },
    ]
}

fn sdf_layout() -> wgpu::VertexBufferLayout<'static> {
    const ATTR: [wgpu::VertexAttribute; 4] =
        wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Uint32x4];
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<GpuSdfInstance>() as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &ATTR,
    }
}

fn glyph_layout() -> wgpu::VertexBufferLayout<'static> {
    const ATTR: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![
        0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Uint32x4
    ];
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<GpuGlyph>() as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &ATTR,
    }
}

fn mat(m: Mat4) -> [[f32; 4]; 4] {
    m.to_cols_array_2d()
}

impl Renderer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let scene_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("scene.wgsl"),
            source: wgpu::ShaderSource::Wgsl(SCENE_WGSL.into()),
        });
        let post_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("post.wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/post.wgsl").into()),
        });

        let uniform_entry = |binding: u32| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let globals_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("globals"),
            entries: &[
                uniform_entry(0),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
                // Point light shadow faces and their matrices.
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                // How far the walls are round each light (`walls`).
                wgpu::BindGroupLayoutEntry {
                    binding: 6,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let shadow_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shadow globals"),
            entries: &[uniform_entry(0)],
        });

        let globals_size = std::mem::size_of::<Globals>() as u64;
        let globals_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: globals_size,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let shadow_globals_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("shadow globals"),
            size: globals_size,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let lights = DynBuffer::new(
            device,
            "point lights",
            wgpu::BufferUsages::STORAGE,
            (std::mem::size_of::<GpuPointLight>() * MAX_POINT_LIGHTS) as u64,
        );

        let shadow_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shadow map"),
            size: wgpu::Extent3d { width: SHADOW_SIZE, height: SHADOW_SIZE, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let shadow_view = shadow_tex.create_view(&Default::default());
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });

        let point_shadows = crate::shadows::PointShadows::new(device, &shadow_layout, globals_size);
        let light_walls = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("walls round the lights"),
            size: (MAX_POINT_LIGHTS * crate::walls::DIRECTIONS * 4) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let globals_bg = Self::make_globals_bg(
            device,
            &globals_layout,
            &globals_buf,
            &lights.buf,
            &shadow_view,
            &shadow_sampler,
            &point_shadows,
            &light_walls,
        );
        let shadow_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shadow globals"),
            layout: &shadow_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: shadow_globals_buf.as_entire_binding() }],
        });

        let materials = MaterialBuffer::new(device);
        let main_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("main"),
            bind_group_layouts: &[Some(&globals_layout), Some(&materials.layout)],
            immediate_size: 0,
        });
        let shadow_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shadow"),
            bind_group_layouts: &[Some(&shadow_layout)],
            immediate_size: 0,
        });

        let color_targets = [
            Some(wgpu::ColorTargetState { format: HDR_FORMAT, blend: None, write_mask: wgpu::ColorWrites::ALL }),
            Some(wgpu::ColorTargetState { format: NORMAL_FORMAT, blend: None, write_mask: wgpu::ColorWrites::ALL }),
        ];
        let depth_main = Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: Default::default(),
            bias: Default::default(),
        });
        let depth_shadow = Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: Default::default(),
            bias: wgpu::DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 },
        });
        let ms = wgpu::MultisampleState { count: SAMPLES, mask: !0, alpha_to_coverage_enabled: false };

        let vl = vertex_layouts();
        let mesh_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("mesh"),
            layout: Some(&main_layout),
            vertex: wgpu::VertexState {
                module: &scene_shader,
                entry_point: Some("vs_mesh"),
                compilation_options: Default::default(),
                buffers: &[Some(vl[0].clone()), Some(vl[1].clone())],
            },
            // No culling: back faces become visible only where cutaway opened a solid, and are
            // drawn as flat caps.
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: depth_main.clone(),
            multisample: ms,
            fragment: Some(wgpu::FragmentState {
                module: &scene_shader,
                entry_point: Some("fs_mesh"),
                compilation_options: Default::default(),
                targets: &color_targets,
            }),
            multiview_mask: None,
            cache: None,
        });
        let sdf_buffers = [sdf_layout()];
        let sdf_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sdf"),
            layout: Some(&main_layout),
            vertex: wgpu::VertexState {
                module: &scene_shader,
                entry_point: Some("vs_sdf"),
                compilation_options: Default::default(),
                buffers: &[Some(sdf_buffers[0].clone())],
            },
            primitive: wgpu::PrimitiveState { cull_mode: Some(wgpu::Face::Front), ..Default::default() },
            depth_stencil: depth_main,
            multisample: ms,
            fragment: Some(wgpu::FragmentState {
                module: &scene_shader,
                entry_point: Some("fs_sdf"),
                compilation_options: Default::default(),
                targets: &color_targets,
            }),
            multiview_mask: None,
            cache: None,
        });
        // The sky fills what nothing covered: on the far plane, after everything solid.
        let sky_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sky"),
            layout: Some(&main_layout),
            vertex: wgpu::VertexState {
                module: &scene_shader,
                entry_point: Some("vs_sky"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: ms,
            fragment: Some(wgpu::FragmentState {
                module: &scene_shader,
                entry_point: Some("fs_sky"),
                compilation_options: Default::default(),
                targets: &color_targets,
            }),
            multiview_mask: None,
            cache: None,
        });
        let mesh_shadow_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("mesh shadow"),
            layout: Some(&shadow_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &scene_shader,
                entry_point: Some("vs_mesh_shadow"),
                compilation_options: Default::default(),
                buffers: &[Some(vl[0].clone()), Some(vl[1].clone())],
            },
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: depth_shadow.clone(),
            multisample: Default::default(),
            fragment: None,
            multiview_mask: None,
            cache: None,
        });
        let sdf_shadow_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sdf shadow"),
            layout: Some(&shadow_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &scene_shader,
                entry_point: Some("vs_sdf"),
                compilation_options: Default::default(),
                buffers: &[Some(sdf_buffers[0].clone())],
            },
            primitive: wgpu::PrimitiveState { cull_mode: Some(wgpu::Face::Front), ..Default::default() },
            depth_stencil: depth_shadow,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &scene_shader,
                entry_point: Some("fs_sdf_shadow"),
                compilation_options: Default::default(),
                targets: &[],
            }),
            multiview_mask: None,
            cache: None,
        });

        let post_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("post"),
            entries: &[
                uniform_entry(0),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: true,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: true,
                    },
                    count: None,
                },
                // Bloom glow, distortion offsets, linear sampler.
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 6,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                // Hazy air: the sun's shadow map, its comparison sampler and the point lights.
                wgpu::BindGroupLayoutEntry {
                    binding: 7,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 8,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 9,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let post_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("post"),
            bind_group_layouts: &[Some(&post_layout)],
            immediate_size: 0,
        });
        let post_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("post"),
            size: std::mem::size_of::<PostUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // Text: SDF font atlas + an alpha-to-coverage pipeline.
        let atlas = crate::text::FontAtlas::new();
        let atlas_tex = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("font atlas"),
                size: wgpu::Extent3d { width: atlas.width, height: atlas.height, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &atlas.pixels,
        );
        let atlas_view = atlas_tex.create_view(&Default::default());
        let atlas_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("font sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let text_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("text"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let text_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("text"),
            layout: &text_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&atlas_view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&atlas_sampler) },
            ],
        });
        let text_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("text"),
            bind_group_layouts: &[Some(&globals_layout), Some(&text_layout)],
            immediate_size: 0,
        });
        let glyph_buffers = [glyph_layout()];
        let text_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("text"),
            layout: Some(&text_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &scene_shader,
                entry_point: Some("vs_text"),
                compilation_options: Default::default(),
                buffers: &[Some(glyph_buffers[0].clone())],
            },
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: wgpu::DepthBiasState { constant: -4, slope_scale: -1.0, clamp: 0.0 },
            }),
            multisample: wgpu::MultisampleState { count: SAMPLES, mask: !0, alpha_to_coverage_enabled: true },
            fragment: Some(wgpu::FragmentState {
                module: &scene_shader,
                entry_point: Some("fs_text"),
                compilation_options: Default::default(),
                targets: &color_targets,
            }),
            multiview_mask: None,
            cache: None,
        });
        let text_instances = DynBuffer::new(device, "glyphs", wgpu::BufferUsages::VERTEX, 16 * 1024);
        let dyn_vertices = DynBuffer::new(device, "dynamic vertices", wgpu::BufferUsages::VERTEX, 64 * 1024);
        let dyn_indices = DynBuffer::new(device, "dynamic indices", wgpu::BufferUsages::INDEX, 32 * 1024);

        let mesh_instances = DynBuffer::new(device, "mesh instances", wgpu::BufferUsages::VERTEX, 64 * 1024);
        let sdf_instances = DynBuffer::new(device, "sdf instances", wgpu::BufferUsages::VERTEX, 16 * 1024);

        Self {
            device: device.clone(),
            queue: queue.clone(),
            meshes: HashMap::new(),
            globals_buf,
            shadow_globals_buf,
            lights,
            globals_layout,
            globals_bg,
            shadow_bg,
            shadow_view,
            shadow_sampler,
            mesh_pipeline,
            sdf_pipeline,
            sky_pipeline,
            mesh_shadow_pipeline,
            sdf_shadow_pipeline,
            post_layout,
            post_pipeline_layout,
            post_shader,
            post_pipelines: HashMap::new(),
            post_buf,
            targets: None,
            mesh_instances,
            sdf_instances,
            text_pipeline,
            text_bg,
            text_instances,
            atlas,
            dyn_vertices,
            dyn_indices,
            bloom: crate::fx::Bloom::new(device),
            distort: crate::fx::Distort::new(device),
            particles: crate::fx::Particles::new(device),
            lin_sampler: crate::fx::linear_sampler(device),
            point_shadows,
            light_walls,
            rounds: Default::default(),
            upscale: crate::upscale::Upscale::new(device),
            frame: 0,
            stats: RenderStats::default(),
            render_scale: 1.0,
            max_shadow_lights: crate::shadows::MAX_SHADOW_LIGHTS,
            draw_all: false,
            face_prints: vec![0; crate::shadows::MAX_SHADOW_LIGHTS * 6],
            materials,
        }
    }

    fn make_globals_bg(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        globals: &wgpu::Buffer,
        lights: &wgpu::Buffer,
        shadow_view: &wgpu::TextureView,
        shadow_sampler: &wgpu::Sampler,
        points: &crate::shadows::PointShadows,
        light_walls: &wgpu::Buffer,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("globals"),
            layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: lights.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(shadow_view) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(shadow_sampler) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&points.view) },
                wgpu::BindGroupEntry { binding: 5, resource: points.mats.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 6, resource: light_walls.as_entire_binding() },
            ],
        })
    }

    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    /// Clears transient particles when switching between the game and an isolated preview.
    pub fn clear_particles(&mut self) {
        self.particles.clear();
    }

    /// Uploads (or replaces) a mesh under `key`.
    pub fn upsert_mesh(&mut self, key: MeshKey, data: &MeshData) {
        let vbuf = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("mesh vertices"),
            contents: bytemuck::cast_slice(&data.vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let ibuf = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("mesh indices"),
            contents: bytemuck::cast_slice(&data.indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        let sphere = key.bounding_sphere().unwrap_or_else(|| data.bounding_sphere());
        self.meshes.insert(key, GpuMesh { vbuf, ibuf, index_count: data.indices.len() as u32, sphere, last_used: self.frame });
    }

    pub fn has_mesh(&self, key: MeshKey) -> bool {
        self.meshes.contains_key(&key)
    }

    pub fn remove_mesh(&mut self, key: MeshKey) {
        self.meshes.remove(&key);
    }

    fn ensure_targets(&mut self, size: (u32, u32)) {
        if self.targets.as_ref().is_some_and(|t| t.size == size) {
            return;
        }
        let extent = wgpu::Extent3d { width: size.0.max(1), height: size.1.max(1), depth_or_array_layers: 1 };
        let make = |label: &str, format: wgpu::TextureFormat, samples: u32, usage: wgpu::TextureUsages| {
            self.device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: extent,
                    mip_level_count: 1,
                    sample_count: samples,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let rt = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let tb = wgpu::TextureUsages::TEXTURE_BINDING;
        let hdr_ms = make("hdr ms", HDR_FORMAT, SAMPLES, rt);
        let hdr = make("hdr", HDR_FORMAT, 1, rt | tb);
        let normal_ms = make("normal ms", NORMAL_FORMAT, SAMPLES, rt | tb);
        let depth_ms = make("depth ms", DEPTH_FORMAT, SAMPLES, rt | tb);
        self.bloom.resize(&self.device, &self.queue, size, &hdr);
        self.distort.resize(&self.device, size);
        let post_bg = self.make_post_bg(&hdr, &depth_ms, &normal_ms);
        self.targets = Some(FrameTargets { size, hdr_ms, hdr, normal_ms, depth_ms, post_bg });
    }

    fn make_post_bg(
        &self,
        hdr: &wgpu::TextureView,
        depth_ms: &wgpu::TextureView,
        normal_ms: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("post"),
            layout: &self.post_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.post_buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(hdr) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(depth_ms) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(normal_ms) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(self.bloom.view().unwrap()) },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(self.distort.view().unwrap()) },
                wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::Sampler(&self.lin_sampler) },
                wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::TextureView(&self.shadow_view) },
                wgpu::BindGroupEntry { binding: 8, resource: wgpu::BindingResource::Sampler(&self.shadow_sampler) },
                wgpu::BindGroupEntry { binding: 9, resource: self.lights.buf.as_entire_binding() },
            ],
        })
    }

    fn post_pipeline(&mut self, format: wgpu::TextureFormat) -> &wgpu::RenderPipeline {
        if !self.post_pipelines.contains_key(&format) {
            let p = self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("post"),
                layout: Some(&self.post_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &self.post_shader,
                    entry_point: Some("vs_full"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &self.post_shader,
                    entry_point: Some("fs_post"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            });
            self.post_pipelines.insert(format, p);
        }
        &self.post_pipelines[&format]
    }

    /// Light view-projection for the sun, snapped to shadow texels to avoid shimmering.
    fn light_matrix(scene: &Scene) -> (Mat4, f32) {
        let dir = scene.sun.direction.normalize_or(Vec3::NEG_Y);
        let r = scene.sun.shadow_radius.max(1.0);
        let up = if dir.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y };
        let right = dir.cross(up).normalize();
        let up2 = right.cross(dir);
        let texel = 2.0 * r / SHADOW_SIZE as f32;
        let c = scene.sun.shadow_center;
        let (cx, cy) = (c.dot(right), c.dot(up2));
        let snapped = c + right * ((cx / texel).round() * texel - cx) + up2 * ((cy / texel).round() * texel - cy);
        let depth = r * 6.0;
        let view = glam::camera::rh::view::look_to_mat4(snapped - dir * depth * 0.5, dir, up2);
        let proj = glam::camera::rh::proj::directx::orthographic(-r, r, -r, r, 0.0, depth);
        (proj * view, texel)
    }

    /// The size the scene is drawn at for a target of `size` (see `render_scale`).
    pub fn internal_size(&self, size: (u32, u32)) -> (u32, u32) {
        let s = self.render_scale.clamp(0.1, 1.0);
        if s >= 0.999 {
            return size;
        }
        (((size.0 as f32 * s).round() as u32).max(1), ((size.1 as f32 * s).round() as u32).max(1))
    }

    /// Records the whole frame into `encoder`, writing the final image into `target`.
    pub fn render(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        scene: &Scene,
        target: &wgpu::TextureView,
        target_format: wgpu::TextureFormat,
        size: (u32, u32),
    ) {
        self.render_in(encoder, scene, target, target_format, size, None);
    }

    /// Several pictures beside each other in one target (split screen; one fills it), each given to the GPU by itself:
    /// they share the renderer's buffers.
    pub fn render_parts(&mut self, parts: &[(Scene, Part)], target: &wgpu::TextureView, target_format: wgpu::TextureFormat) {
        for (i, (scene, part)) in parts.iter().enumerate() {
            let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("part") });
            let beside = (parts.len() > 1).then_some((*part, i == 0));
            self.render_in(&mut encoder, scene, target, target_format, (part[2], part[3]), beside);
            self.queue.submit([encoder.finish()]);
        }
    }

    fn render_in(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        scene: &Scene,
        target: &wgpu::TextureView,
        target_format: wgpu::TextureFormat,
        size: (u32, u32),
        part: Option<(Part, bool)>,
    ) {
        let full = size;
        let size = self.internal_size(full);
        self.ensure_targets(size);
        self.frame += 1;

        // Custom meshes: upload missing ones, evict ones unused for a while.
        for (key, data) in &scene.custom_meshes {
            match self.meshes.get_mut(key) {
                Some(m) => m.last_used = self.frame,
                None => self.upsert_mesh(*key, data),
            }
        }
        let frame = self.frame;
        self.meshes.retain(|k, m| !matches!(k, MeshKey::Custom(_)) || frame - m.last_used < 300);

        // Make sure every referenced mesh exists.
        for inst in &scene.meshes {
            if !self.meshes.contains_key(&inst.mesh) {
                if let Some(data) = inst.mesh.generate() {
                    self.upsert_mesh(inst.mesh, &data);
                }
            }
        }

        // Globals.
        let cam = &scene.camera;
        let view_proj = cam.proj * cam.view;
        let (light_vp, texel) = Self::light_matrix(scene);
        let sun_dir = scene.sun.direction.normalize_or(Vec3::NEG_Y);
        let sight = crate::cull::Sight::new(cam, scene.sun.shadows.then_some(sun_dir), scene.cutaway.focus).or_all(self.draw_all);
        // The lights that reach into the picture; the nearest to the point of interest, if there
        // are too many.
        let mut light_order: Vec<usize> = (0..scene.point_lights.len())
            .filter(|&i| sight.sees(scene.point_lights[i].position, scene.point_lights[i].radius))
            .collect();
        if light_order.len() > MAX_POINT_LIGHTS {
            let focus = scene.cutaway.focus;
            let score = |i: usize| {
                let l = &scene.point_lights[i];
                (l.position.distance(focus) - l.radius).max(0.0)
            };
            light_order.sort_by(|&a, &b| score(a).total_cmp(&score(b)));
            light_order.truncate(MAX_POINT_LIGHTS);
        }
        let n_lights = light_order.len();
        let cut = &scene.cutaway;
        let mut globals = Globals {
            view_proj: mat(view_proj),
            inv_view_proj: mat(view_proj.inverse()),
            light_view_proj: mat(light_vp),
            eye: [cam.eye.x, cam.eye.y, cam.eye.z, if cam.ortho { 0.0 } else { 1.0 }],
            forward: cam.forward.normalize_or(Vec3::NEG_Z).extend(0.0).to_array(),
            sun_dir: [sun_dir.x, sun_dir.y, sun_dir.z, if scene.sun.shadows { 1.0 } else { 0.0 }],
            sun_color: scene.sun.color.extend(1.0).to_array(),
            sky_color: scene.ambient.sky.extend(1.0).to_array(),
            ground_color: scene.ambient.ground.extend(1.0).to_array(),
            cut: [cut.focus.x, cut.focus.y, cut.focus.z, cut.cut_height],
            cut2: [cut.cut_radius, if cut.height_cut { 1.0 } else { 0.0 }, cut.fade_radius, if cut.fade { 1.0 } else { 0.0 }],
            // w: metres per pixel at 1 m (perspective) or in all (orthographic), for materials.
            params: [scene.time, n_lights as f32, texel, 2.0 / (cam.proj.y_axis.y.abs().max(1e-6) * size.1.max(1) as f32)],
            style: [scene.style.flat_shadow, scene.style.cel_bands, scene.style.rim, scene.style.specular],
            viewport: [size.0 as f32, size.1 as f32, 1.0 / size.0.max(1) as f32, 1.0 / size.1.max(1) as f32],
            fog: scene.fog.color.extend(if scene.fog.enabled { 1.0 } else { 0.0 }).to_array(),
            fog2: [scene.fog.center.x, scene.fog.center.z, scene.fog.start, scene.fog.end.max(scene.fog.start + 0.01)],
            cut3: [cut.front_cut, if cut.front_cut > 0.0 { 1.0 } else { 0.0 }, cut.keep_below, 0.0],
            wind: {
                let w = &scene.wind;
                let d = w.direction.normalize_or(glam::Vec2::X);
                [d.x, d.y, w.strength, w.gusts]
            },
            push: scene.wind.pusher.extend(scene.wind.push_radius).to_array(),
            horizon: scene.clear_color.extend(0.0).to_array(),
            sky_top: scene.sky.map_or(Vec3::ZERO.extend(0.0), |s| s.top.extend(s.stars)).to_array(),
        };
        self.queue.write_buffer(&self.globals_buf, 0, bytemuck::bytes_of(&globals));
        self.materials.upload(&self.device, &self.queue, scene);
        let globals_sun_dir = globals.sun_dir;
        globals.view_proj = mat(light_vp);
        globals.eye = [0.0, 0.0, 0.0, 0.0];
        globals.forward = sun_dir.extend(0.0).to_array();
        globals.cut2 = [0.0; 4];
        globals.cut3 = [0.0; 4];
        self.queue.write_buffer(&self.shadow_globals_buf, 0, bytemuck::bytes_of(&globals));

        // Shadow-casting point lights nearest the camera target get the shadow slots.
        let mut casters: Vec<usize> = light_order.iter().copied().filter(|&i| scene.point_lights[i].shadows).collect();
        casters.sort_by(|&a, &b| {
            let d = |i: usize| scene.point_lights[i].position.distance_squared(scene.cutaway.focus);
            d(a).total_cmp(&d(b))
        });
        casters.truncate(crate::shadows::MAX_SHADOW_LIGHTS.min(self.max_shadow_lights));
        // Each light keeps the slot it had, so that a face where nothing moved keeps its picture
        // when another light comes or goes.
        let casters =
            self.point_shadows.assign(&casters.iter().map(|&i| scene.point_lights[i].position).collect::<Vec<_>>(), &casters);
        let shadow_slots = casters.len();
        let mut mats: Vec<[[f32; 4]; 4]> = Vec::with_capacity(shadow_slots * 6);
        let mut face_casters: Vec<Caster> = Vec::with_capacity(shadow_slots);
        for (slot, &i) in casters.iter().enumerate() {
            let l = &scene.point_lights[i];
            let faces = crate::shadows::face_matrices(l.position, l.radius);
            face_casters.push(Caster {
                pos: l.position,
                radius: l.radius,
                faces: faces.map(|(_, m)| crate::cull::Frustum::new(m)),
            });
            for (f, (dir, m)) in faces.into_iter().enumerate() {
                mats.push(mat(m));
                let mut g = globals;
                g.view_proj = mat(m);
                g.eye = [l.position.x, l.position.y, l.position.z, 1.0];
                g.forward = dir.extend(0.0).to_array();
                self.queue.write_buffer(&self.point_shadows.faces[slot * 6 + f].0, 0, bytemuck::bytes_of(&g));
            }
        }
        if !mats.is_empty() {
            self.queue.write_buffer(&self.point_shadows.mats, 0, bytemuck::cast_slice(&mats));
        }
        let mut lights: Vec<GpuPointLight> = light_order
            .iter()
            .map(|&i| (i, &scene.point_lights[i]))
            .map(|(i, l)| GpuPointLight {
                pos_radius: [l.position.x, l.position.y, l.position.z, l.radius],
                // w = shadow slot + 1 (0 = no shadows, -1 = no halo either).
                color: l
                    .color
                    .extend(match casters.iter().position(|&c| c == i) {
                        Some(s) => s as f32 + 1.0,
                        None if l.halo => 0.0,
                        None => -1.0,
                    })
                    .to_array(),
            })
            .collect();
        let lit = light_order.iter().map(|&i| (scene.point_lights[i].position, scene.point_lights[i].radius));
        if let Some(table) = self.rounds.table(lit, &scene.walls) {
            self.queue.write_buffer(&self.light_walls, 0, bytemuck::cast_slice(table));
        }
        if lights.is_empty() {
            lights.push(GpuPointLight::zeroed());
        }
        if self.lights.write(&self.device, &self.queue, bytemuck::cast_slice(&lights)) {
            // A new lights buffer: the composite reads it too (lamp halos).
            if let Some(t) = &self.targets {
                let bg = self.make_post_bg(&t.hdr, &t.depth_ms, &t.normal_ms);
                self.targets.as_mut().unwrap().post_bg = bg;
            }
            self.globals_bg = Self::make_globals_bg(
                &self.device,
                &self.globals_layout,
                &self.globals_buf,
                &self.lights.buf,
                &self.shadow_view,
                &self.shadow_sampler,
                &self.point_shadows,
                &self.light_walls,
            );
        }

        // What each pass draws: every instance's sphere against the camera, the sun's map and the
        // faces of the shadow-casting lights.
        let sun_map = crate::cull::Frustum::new(light_vp);
        let passes_of = |center: Vec3, radius: f32, flags: u32| -> u32 {
            let casts = flags & crate::scene::flags::NO_SHADOW == 0;
            let seen = if flags & crate::scene::flags::ONLY_SHADOW == 0 { IN_SCENE } else { 0 };
            if self.draw_all {
                return if casts { !IN_SCENE | seen } else { seen };
            }
            let mut bits = if sight.camera.sees(center, radius) { seen } else { 0 };
            if casts {
                if sun_map.sees(center, radius) && sight.shades(center, radius) {
                    bits |= IN_SUN;
                }
                for (slot, c) in face_casters.iter().enumerate() {
                    bits |= c.bits(slot, center, radius);
                }
            }
            bits
        };
        let no_shadow = crate::scene::flags::NO_SHADOW;
        // This frame's meshes, in the order they are met: static geometry comes grouped by mesh,
        // so looking the last one up again is rare.
        let mut slots: Vec<MeshKey> = Vec::new();
        let mut slot_of: HashMap<MeshKey, (u32, (Vec3, f32))> = HashMap::new();
        let mut last: Option<(MeshKey, u32, (Vec3, f32))> = None;
        let mut picks: Vec<Pick> = Vec::with_capacity(scene.meshes.len());
        for (index, m) in scene.meshes.iter().enumerate() {
            let (slot, sphere) = match last {
                Some((key, slot, sphere)) if key == m.mesh => (slot, sphere),
                _ => {
                    let found = match slot_of.get(&m.mesh) {
                        Some(x) => *x,
                        None => {
                            let Some(mesh) = self.meshes.get(&m.mesh).filter(|x| x.index_count > 0) else { continue };
                            let x = (slots.len() as u32, mesh.sphere);
                            slots.push(m.mesh);
                            slot_of.insert(m.mesh, x);
                            x
                        }
                    };
                    last = Some((m.mesh, found.0, found.1));
                    found
                }
            };
            let (center, radius) = crate::cull::mesh_sphere(m, sphere);
            let passes = passes_of(center, radius, m.flags);
            if passes != 0 {
                picks.push(Pick { index: index as u32, slot, passes });
            }
        }
        // Grouped by mesh (a stable counting sort).
        let mut starts = vec![0u32; slots.len() + 1];
        for p in &picks {
            starts[p.slot as usize + 1] += 1;
        }
        for i in 0..slots.len() {
            starts[i + 1] += starts[i];
        }
        let mut sorted = vec![Pick { index: 0, slot: 0, passes: 0 }; picks.len()];
        for p in &picks {
            sorted[starts[p.slot as usize] as usize] = *p;
            starts[p.slot as usize] += 1;
        }
        let picks = sorted;
        let sdf_picks: Vec<Pick> = scene
            .sdfs
            .iter()
            .enumerate()
            .filter_map(|(index, s)| {
                let (center, radius) = crate::cull::sdf_sphere(s);
                let passes = passes_of(center, radius, s.flags);
                (passes != 0).then_some(Pick { index: index as u32, slot: 0, passes })
            })
            .collect();
        let casts_dynamic = scene.dynamic.iter().any(|d| d.flags & no_shadow == 0 && !d.data.indices.is_empty());
        let main_meshes = picks.iter().filter(|p| p.passes & IN_SCENE != 0).count();
        let main_sdfs = sdf_picks.iter().filter(|p| p.passes & IN_SCENE != 0).count();

        // The passes to draw: the scene, the sun, and each light's face where something changed
        // since it was last drawn (a face keeps its depth from frame to frame).
        let mut draws = [false; PASSES];
        draws[0] = true;
        draws[1] = scene.sun.shadows;
        let mut prints = [0u64; PASSES - 2];
        if shadow_slots > 0 {
            for (slot, &i) in casters.iter().enumerate() {
                let l = &scene.point_lights[i];
                let at = [l.position.x.to_bits(), l.position.y.to_bits(), l.position.z.to_bits(), l.radius.to_bits()];
                prints[slot * 6..slot * 6 + 6].fill(mix(0xcbf2_9ce4_8422_2325, &at));
            }
            // Leaves and grass move with the clock: their shadows follow eight times a second.
            let clock = (scene.time * 8.0) as u32;
            let swaying = crate::scene::flags::SWAY | crate::scene::flags::GRASS;
            let mut add = |passes: u32, print: u64| {
                let mut faces = passes >> 2;
                while faces != 0 {
                    let f = faces.trailing_zeros() as usize;
                    faces &= faces - 1;
                    if let Some(p) = prints.get_mut(f) {
                        *p = mix(*p, &[print as u32, (print >> 32) as u32]);
                    }
                }
            };
            for p in picks.iter().filter(|p| p.passes >> 2 != 0) {
                let m = &scene.meshes[p.index as usize];
                let t: &[f32; 16] = m.transform.as_ref();
                let moves = if m.flags & swaying != 0 { clock } else { 0 };
                add(p.passes, mix(mix(p.slot as u64 + 1, bytemuck::cast_slice(t)), &[m.flags, moves]));
            }
            for p in sdf_picks.iter().filter(|p| p.passes >> 2 != 0) {
                let s = &scene.sdfs[p.index as usize];
                let at = [s.a.x, s.a.y, s.a.z, s.ra, s.b.x, s.b.y, s.b.z, s.rb];
                let moves = if s.flags & swaying != 0 { clock } else { 0 };
                add(p.passes, mix(mix(0, bytemuck::cast_slice(&at)), &[s.flags, moves]));
            }
            for f in 0..shadow_slots * 6 {
                draws[2 + f] = casts_dynamic || self.face_prints[f] != prints[f];
                self.face_prints[f] = if casts_dynamic { 0 } else { prints[f] };
            }
        }

        // The instance buffers: each pass's own run, by mesh.
        let mut gpu_meshes: Vec<GpuMeshInstance> = Vec::with_capacity(picks.len() * 2 + scene.dynamic.len());
        let mut batches: Vec<Vec<(u32, u32, u32)>> = vec![Vec::new(); PASSES]; // per pass: mesh slot, start, end
        let mut gpu_sdfs: Vec<GpuSdfInstance> = Vec::with_capacity(sdf_picks.len() * 2);
        let mut sdf_runs = vec![(0u32, 0u32); PASSES];
        for pass in (0..PASSES).filter(|p| draws[*p]) {
            let bit = 1u32 << pass;
            for p in picks.iter().filter(|p| p.passes & bit != 0) {
                let m = &scene.meshes[p.index as usize];
                let at = gpu_meshes.len() as u32;
                gpu_meshes.push(GpuMeshInstance {
                    model: mat(m.transform),
                    color: m.color.extend(m.emissive).to_array(),
                    params: [m.style as u32, m.flags, m.group, self.materials.param(m.material)],
                    ext: m.ext.extend(0.0).to_array(),
                });
                match batches[pass].last_mut() {
                    Some(b) if b.0 == p.slot => b.2 = at + 1,
                    _ => batches[pass].push((p.slot, at, at + 1)),
                }
            }
            let start = gpu_sdfs.len() as u32;
            for p in sdf_picks.iter().filter(|p| p.passes & bit != 0) {
                let s = &scene.sdfs[p.index as usize];
                gpu_sdfs.push(GpuSdfInstance {
                    a: [s.a.x, s.a.y, s.a.z, s.ra],
                    b: [s.b.x, s.b.y, s.b.z, s.rb],
                    color: s.color.extend(s.emissive).to_array(),
                    params: [s.style as u32, s.flags, s.group, self.materials.param(s.material)],
                });
            }
            sdf_runs[pass] = (start, gpu_sdfs.len() as u32);
        }
        // Dynamic meshes: one instance each (identity transform), after the regular ones.
        let mut dyn_draws: Vec<(u32, u32, i32, u32, bool)> = Vec::new(); // first index, count, base vertex, instance, shadow
        {
            let mut verts: Vec<Vertex> = Vec::new();
            let mut idx: Vec<u32> = Vec::new();
            for d in &scene.dynamic {
                if d.data.indices.is_empty() {
                    continue;
                }
                let inst = gpu_meshes.len() as u32;
                gpu_meshes.push(GpuMeshInstance {
                    model: mat(Mat4::IDENTITY),
                    color: d.color.extend(d.emissive).to_array(),
                    params: [d.style as u32, d.flags, d.group, self.materials.param(d.material)],
                    ext: [0.0; 4],
                });
                dyn_draws.push((
                    idx.len() as u32,
                    d.data.indices.len() as u32,
                    verts.len() as i32,
                    inst,
                    d.flags & no_shadow == 0,
                ));
                verts.extend_from_slice(&d.data.vertices);
                idx.extend_from_slice(&d.data.indices);
            }
            if !dyn_draws.is_empty() {
                self.dyn_vertices.write(&self.device, &self.queue, bytemuck::cast_slice(&verts));
                self.dyn_indices.write(&self.device, &self.queue, bytemuck::cast_slice(&idx));
            }
        }
        let main_batches = batches[0].len() + dyn_draws.len();
        let main_triangles = batches[0]
            .iter()
            .map(|b| (b.2 - b.1) as usize * self.meshes[&slots[b.0 as usize]].index_count as usize / 3)
            .sum::<usize>()
            + dyn_draws.iter().map(|d| d.1 as usize / 3).sum::<usize>();
        self.mesh_instances.write(&self.device, &self.queue, bytemuck::cast_slice(&gpu_meshes));
        self.sdf_instances.write(&self.device, &self.queue, bytemuck::cast_slice(&gpu_sdfs));

        let mut quads = Vec::new();
        let mut gpu_glyphs: Vec<GpuGlyph> = Vec::new();
        for t in &scene.texts {
            // (A letter is at most about its size wide; a block is anchored at its middle or left.)
            let long = t.text.lines().map(|l| l.chars().count()).max().unwrap_or(0) as f32;
            let lines = t.text.lines().count() as f32;
            if !sight.sees(t.origin, t.size * (long + lines * 1.5)) {
                continue;
            }
            quads.clear();
            crate::text::layout(&self.atlas, t, &mut quads);
            let n = t.right.cross(t.up).normalize_or(Vec3::Y);
            for q in &quads {
                gpu_glyphs.push(GpuGlyph {
                    corner: q.corner.extend(n.x).to_array(),
                    ax: q.ax.extend(n.y).to_array(),
                    ay: q.ay.extend(n.z).to_array(),
                    uv: q.uv,
                    color: t.color.extend(t.weight).to_array(),
                    // Group 0: no screen-space outlines around glyph strokes (they speckle small text).
                    params: [t.flags, 0, 0, 0],
                });
            }
        }
        let glyph_count = gpu_glyphs.len() as u32;
        if glyph_count > 0 {
            self.text_instances.write(&self.device, &self.queue, bytemuck::cast_slice(&gpu_glyphs));
        }

        let mut draw_calls = 0;

        // 0. Particles: birth and integration (compute).
        if scene.new_place {
            self.particles.clear();
        }
        self.particles.prepare(encoder, &self.queue, cam, scene.time, &scene.particles);

        // 1. Shadow passes: the sun, then the faces of shadow-casting point lights that changed.
        let mut shadow_targets: Vec<(usize, &wgpu::TextureView, &wgpu::BindGroup)> = Vec::new();
        if draws[1] {
            shadow_targets.push((1, &self.shadow_view, &self.shadow_bg));
        }
        for f in (0..shadow_slots * 6).filter(|f| draws[2 + f]) {
            shadow_targets.push((2 + f, &self.point_shadows.layers[f], &self.point_shadows.faces[f].1));
        }
        let shadow_passes = shadow_targets.len();
        if !scene.sun.shadows {
            // Keep the sun map cleared so nothing stale shadows the scene.
            encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow clear"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.shadow_view,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
        }
        for (which, view, bg) in shadow_targets {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, bg, &[]);
            pass.set_pipeline(&self.mesh_shadow_pipeline);
            pass.set_vertex_buffer(1, self.mesh_instances.buf.slice(..));
            for &(slot, start, end) in &batches[which] {
                let mesh = &self.meshes[&slots[slot as usize]];
                pass.set_vertex_buffer(0, mesh.vbuf.slice(..));
                pass.set_index_buffer(mesh.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..mesh.index_count, 0, start..end);
                draw_calls += 1;
            }
            if !dyn_draws.is_empty() {
                pass.set_vertex_buffer(0, self.dyn_vertices.buf.slice(..));
                pass.set_index_buffer(self.dyn_indices.buf.slice(..), wgpu::IndexFormat::Uint32);
                for &(first, count, base, inst, shadow) in &dyn_draws {
                    if shadow {
                        pass.draw_indexed(first..first + count, base, inst..inst + 1);
                        draw_calls += 1;
                    }
                }
            }
            let (start, end) = sdf_runs[which];
            if end > start {
                pass.set_pipeline(&self.sdf_shadow_pipeline);
                pass.set_vertex_buffer(0, self.sdf_instances.buf.slice(..));
                pass.draw(0..36, start..end);
                draw_calls += 1;
            }
        }

        // 2. Scene pass.
        let t = self.targets.as_ref().expect("targets");
        {
            let cc = scene.clear_color;
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene"),
                color_attachments: &[
                    Some(wgpu::RenderPassColorAttachment {
                        view: &t.hdr_ms,
                        depth_slice: None,
                        resolve_target: Some(&t.hdr),
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color { r: cc.x as f64, g: cc.y as f64, b: cc.z as f64, a: 1.0 }),
                            store: wgpu::StoreOp::Discard,
                        },
                    }),
                    Some(wgpu::RenderPassColorAttachment {
                        view: &t.normal_ms,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                    }),
                ],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &t.depth_ms,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &self.globals_bg, &[]);
            pass.set_bind_group(1, &self.materials.bg, &[]);
            pass.set_pipeline(&self.mesh_pipeline);
            pass.set_vertex_buffer(1, self.mesh_instances.buf.slice(..));
            for &(slot, start, end) in &batches[0] {
                let mesh = &self.meshes[&slots[slot as usize]];
                pass.set_vertex_buffer(0, mesh.vbuf.slice(..));
                pass.set_index_buffer(mesh.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..mesh.index_count, 0, start..end);
                draw_calls += 1;
            }
            if !dyn_draws.is_empty() {
                pass.set_vertex_buffer(0, self.dyn_vertices.buf.slice(..));
                pass.set_index_buffer(self.dyn_indices.buf.slice(..), wgpu::IndexFormat::Uint32);
                for &(first, count, base, inst, _) in &dyn_draws {
                    pass.draw_indexed(first..first + count, base, inst..inst + 1);
                    draw_calls += 1;
                }
            }
            let (start, end) = sdf_runs[0];
            if end > start {
                pass.set_pipeline(&self.sdf_pipeline);
                pass.set_vertex_buffer(0, self.sdf_instances.buf.slice(..));
                pass.draw(0..36, start..end);
                draw_calls += 1;
            }
            if scene.sky.is_some() && !cam.ortho {
                pass.set_pipeline(&self.sky_pipeline);
                pass.draw(0..3, 0..1);
                draw_calls += 1;
            }
            if glyph_count > 0 {
                pass.set_pipeline(&self.text_pipeline);
                pass.set_bind_group(1, &self.text_bg, &[]);
                pass.set_vertex_buffer(0, self.text_instances.buf.slice(..));
                pass.draw(0..6, 0..glyph_count);
                draw_calls += 1;
            }
            if self.particles.draw(&mut pass) {
                draw_calls += 1;
            }
        }

        // 2b. Bloom and distortion.
        let bloom = if scene.post.bloom > 0.0 {
            self.bloom.record(encoder, &self.queue, scene.post.bloom_threshold);
            scene.post.bloom
        } else {
            0.0
        };
        let distorted =
            scene.post.distortion && self.distort.record(encoder, &self.device, &self.queue, cam, scene.time, &scene.distortions);

        // 3. Composite.
        let p = &scene.post;
        let post = PostUniform {
            inv_proj: mat(cam.proj.inverse()),
            view: mat(cam.view),
            // Screen-space bounce light: strength, world radius, pixels per metre at 1 m.
            gi: [p.gi, 1.6, size.1 as f32 * cam.proj.y_axis.y * 0.5, self.frame as f32],
            outline_color: match p.outline_color {
                Some(c) => c.extend(1.0).to_array(),
                None => [0.0; 4],
            },
            outline: [p.outline_px, p.outline_depth, p.outline_normal, if p.outlines { 1.0 } else { 0.0 }],
            tone: [
                p.exposure,
                match p.tonemap {
                    Tonemap::Clamp => 0.0,
                    Tonemap::SoftKnee => 1.0,
                    Tonemap::Aces => 2.0,
                },
                if target_format.is_srgb() { 0.0 } else { 1.0 },
                p.saturation,
            ],
            misc: [p.outline_darken, bloom, if distorted { 1.0 } else { 0.0 }, 0.0],
            fwd: cam.forward.normalize_or(Vec3::NEG_Z).extend(0.0).to_array(),
            filt: {
                let f = &scene.filter;
                [
                    [f.pixelate, f.curvature, f.scanlines, f.scanline_px],
                    [f.dither, f.levels, f.palette as f32, f.split],
                    [f.temperature, f.tint, f.contrast, f.brightness],
                    [f.vignette, f.grain, f.chroma, scene.time],
                    [f.saturation, f.pixel_art, f.pixel_levels, if f.pixel_outline { 1.0 } else { 0.0 }],
                    [
                        p.outline_part as u32 as f32,
                        f.color_part as u32 as f32,
                        f.grade_part as u32 as f32,
                        f.scanline_part as u32 as f32,
                    ],
                    [f.grain_part as u32 as f32, f.chroma_part as u32 as f32, f.stylize_part as u32 as f32, 0.0],
                    [f.stylize as u32 as f32, f.stylize_size, f.stylize_mix, f.stylize_color],
                    [f.transition, f.transition_kind as u32 as f32, f.transition_center.x, f.transition_center.y],
                ]
            },
            inv_view: mat(cam.view.inverse()),
            light_vp: mat(light_vp),
            sun_dir: globals_sun_dir,
            sun_color: scene.sun.color.extend(n_lights as f32).to_array(),
            sky: scene.ambient.sky.extend(0.0).to_array(),
            air: [p.haze, p.haze_height.max(0.1), p.haze_base, p.shafts],
            air2: [p.shafts_forward.clamp(0.0, 0.95), p.halos, 0.0, 0.0],
        };
        self.queue.write_buffer(&self.post_buf, 0, bytemuck::bytes_of(&post));
        self.post_pipeline(target_format);
        // Below full resolution the composite writes a smaller image, stretched over the target (or its part of it).
        let small = (size != full || part.is_some()).then(|| self.upscale.target(&self.device, target_format, size));
        let t = self.targets.as_ref().expect("targets");
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("post"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: small.as_ref().unwrap_or(target),
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.post_pipelines[&target_format]);
            pass.set_bind_group(0, &t.post_bg, &[]);
            pass.draw(0..3, 0..1);
            draw_calls += 1;
        }
        if small.is_some() {
            self.upscale.draw(&self.device, encoder, target, part);
            draw_calls += 1;
        }

        self.stats = RenderStats {
            mesh_instances: main_meshes,
            sdf_instances: main_sdfs,
            glyphs: glyph_count as usize,
            draw_calls,
            meshes_loaded: self.meshes.len(),
            particles: self.particles.slots() as usize,
            batches: main_batches,
            triangles: main_triangles,
            mesh_bytes: self.meshes.values().map(|m| (m.vbuf.size() + m.ibuf.size()) as usize).sum(),
            custom_meshes: self.meshes.keys().filter(|k| matches!(k, MeshKey::Custom(_))).count(),
            lights: n_lights,
            materials: self.materials.len.saturating_sub(1),
            culled: scene.meshes.len() + scene.sdfs.len() - main_meshes - main_sdfs,
            shadow_passes,
        };
    }
}
