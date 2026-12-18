//! The GPU side. One frame is four or five passes over a low-res picture, then an optional stretch to the window:
//!
//! 1. `slices`   every slice of every object, one instanced quad each, into colour + info + depth; then the solid
//!               flat sprites (characters and their blob shadows) into the same three targets
//! 2. `effects`  only when there are any: blended flat sprites, tested against that depth, into `fx` + `glow`
//! 3. `lamps`    1/8 size: which blocks hold glowing pixels
//! 4. `spread`   1/8 size: the same, widened, so the next pass knows where a halo can reach
//! 5. `light`    lighting, outline, halo, ground and shadows, per pixel, with the effects laid over the result
//!
//! The picture is low-res on purpose: one picture pixel is one slice pixel, as in the skill's viewer.

use crate::assets::{Assets, ATLAS_W};
use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

const COLOUR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
// r = height, g = flags, b = the pixel's normal on screen (octahedral, 8 + 8 bits; 0: none), a = its ramp | bias << 8
const INFO: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Uint;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const LAMPS: wgpu::TextureFormat = wgpu::TextureFormat::R8Uint;

/// Lifts are divided by this to make a depth, so nothing may be raised further than this many px.
pub const DEPTH_RANGE: f32 = 1024.0;
/// Room round the picture, in world px, that the sun's view also covers, so things just off screen still cast.
const SUN_MARGIN: u32 = 192;

/// The sun's view: as wide as the picture and as deep as its ground at the flattest tilt, plus the margin all round.
fn sun_map_size(size: (u32, u32)) -> (u32, u32) {
    (size.0 + 2 * SUN_MARGIN, size.1 * 2 + 2 * SUN_MARGIN)
}
pub const FLAG_SHADOW: i16 = 256;
/// `Instance::misc[3]`: the object is drawn at a scale other than 1. Its `rot` then carries the scale: the first
/// pair is cos, sin times the scale, the second pair cos, sin divided by it.
pub const FLAG_SCALED: i16 = i16::MIN;
/// Room in `Globals` for things that push swaying objects aside.
pub const MAX_PUSHERS: usize = 16;
/// Lights the light pass can shine at once: the scene's nearest to the camera.
pub const MAX_LIGHTS: usize = 16;
/// `Instance::misc[3]` bits for a flash of 0..1: 63 steps toward white, above the shadow bit.
pub fn flash_flags(flash: f32) -> i16 {
    ((flash.clamp(0.0, 1.0) * 63.0 + 0.5) as i16) << 9
}

/// `SpriteInstance::misc[3]` bits.
pub const SPRITE_ADDITIVE: i16 = 1;
pub const SPRITE_GLOW: i16 = 2;
/// A blob shadow: `misc[0..2]` are its radii and nothing is read from the atlas.
pub const SPRITE_BLOB: i16 = 4;

/// One flat sprite on screen (a character, its blob shadow, an effect or a particle). 48 bytes.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct SpriteInstance {
    /// The ground point in the world.
    pub anchor: [f32; 2],
    /// Px above the ground (for a blob shadow: how far it slides), scale, spin on screen in radians, and px added
    /// to the depth so an effect is not cut by the thing it sits on.
    pub lss: [f32; 4],
    /// x, y in the sprite atlas and width, height of the cell.
    pub rect: [u16; 4],
    /// The cell's pivot x, y (blob: radii x, y), the height the lighting sees, flags.
    pub misc: [i16; 4],
    /// Multiplies the colour; the last byte is the opacity (effects only).
    pub tint: [u8; 4],
    /// Flash toward white 0..255, then unused.
    pub extra: [u8; 4],
}

/// One slice on screen. 64 bytes.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Instance {
    /// The object's place in the world.
    pub anchor: [f32; 2],
    /// This slice's pivot relative to the object's pivot, in slice px (zero for the body).
    pub part: [f32; 2],
    /// cos, sin of the object's turn on screen, then cos, sin of this slice's turn.
    pub rot: [f32; 4],
    /// Lift in px (for a shadow: its offset), the object's animation time, depth, and bend: how many px this slice
    /// moves sideways when the wind or a pusher leans its object right over (0 for anything that does not sway).
    pub ltd: [f32; 4],
    /// x, y in the atlas and width, height of the trimmed slice.
    pub rect: [u16; 4],
    /// Trimmed rectangle's corner relative to the pivot (x, y), height, flags: blink base | light scale << 6 | shadow
    /// | `flash_flags`.
    pub misc: [i16; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Globals {
    /// Picture width, height, squash, unused.
    pub view: [f32; 4],
    /// Camera centre x, y in the world, cos and sin of its turn.
    pub cam: [f32; 4],
    /// Screen shake: whole px the picture is knocked aside this frame (x, y), then how far the ground has moved across the
    /// screen since the first frame, which `Renderer::draw` fills in.
    pub shake: [f32; 4],
    /// Light direction x, y on screen, outline on, lighting on.
    pub light: [f32; 4],
    /// 0 flat colour / 1 city streets / 2 meadow. Streets: street pitch x, y, unused. Meadow: how far the path
    /// swings either side, the length of one swing, half the path's width, all in px.
    pub ground: [f32; 4],
    /// Streets: block width, height, unused. Meadow: the yard's middle x, y and radius (the path runs south from it).
    pub ground2: [f32; 4],
    /// Flat ground colour, 0..255.
    pub bg: [f32; 4],
    /// World width, height, then the cutaway's middle x, y (see `Scene::cut`).
    pub world: [f32; 4],
    /// Wind direction x, y in the world (length 1), strength (how far a full gust leans a swaying top, 0..1), time in seconds.
    pub wind: [f32; 4],
    /// Gust length in px (crest to crest), gust speed in px a second, number of pushers in use, the cutaway's height (0: no cutaway).
    pub wind2: [f32; 4],
    /// Things swaying objects lean away from: x, y in the world, radius in px, strength (1 leans a top right over).
    pub pushers: [[f32; 4]; MAX_PUSHERS],
    pub blink: [[f32; 4]; 128],
    /// The time of day's colour: every pixel but a lamp's is multiplied by rgb (w: 1 if there is a grade at all)...
    pub grade_mul: [f32; 4],
    /// ...and has this added, 0..255 (w: number of lights in use).
    pub grade_add: [f32; 4],
    /// Lights: x, y in the world, radius in px, strength 0..1 (how far it takes what it lights back to its own colours).
    pub lights: [[f32; 4]; MAX_LIGHTS],
    /// Their colours, 0..1.
    pub light_col: [[f32; 4]; MAX_LIGHTS],
    /// A stream across the meadow: the y it runs along, how far it swings either side, the px one swing takes, and
    /// half its width (0: no stream).
    pub water: [f32; 4],
    /// Rain 0..1, fog 0..1, the dither pattern's size (0: noise), steps of brightness in a light.
    pub weather: [f32; 4],
    /// Sight (`Scene::sight`): cell size in world px, 1 when on, knee: the height in slices a wall left as a stub
    /// is drawn to, and how much of what it leaves out is still drawn (fading out).
    pub sight: [f32; 4],
    /// Mood: on (1), warmth of sun and coolness of shade 0..1, contact shadow strength 0..1, ambient left in shade.
    pub mood: [f32; 4],
    /// The light grid (`Scene::glow`): the world px of its corner x, y, the slice its lowest cells start at, 1 when on.
    pub grid: [f32; 4],
}

/// The passes `Renderer::pass_times` reports, in order.
pub const PASSES: usize = 5;

pub async fn open_gpu(instance: &wgpu::Instance, surface: Option<&wgpu::Surface<'_>>) -> Result<(wgpu::Adapter, wgpu::Device, wgpu::Queue), String> {
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: surface,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        })
        .await
        .map_err(|e| format!("no graphics adapter: {e}"))?;
    // pass timing is read back by waiting on the GPU, which a browser does not allow
    let features = if cfg!(target_arch = "wasm32") { wgpu::Features::empty() } else { adapter.features() & wgpu::Features::TIMESTAMP_QUERY };
    let limits = wgpu::Limits { max_texture_dimension_2d: adapter.limits().max_texture_dimension_2d, ..Default::default() };
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor { label: None, required_features: features, required_limits: limits, ..Default::default() })
        .await
        .map_err(|e| format!("no graphics device: {e}"))?;
    Ok((adapter, device, queue))
}

struct Targets {
    size: (u32, u32),
    colour: wgpu::TextureView,
    info: wgpu::TextureView,
    depth: wgpu::TextureView,
    lamps: wgpu::TextureView,
    spread: wgpu::TextureView,
    fx: wgpu::TextureView,
    glow: wgpu::TextureView,
    picture: wgpu::Texture,
    picture_view: wgpu::TextureView,
    /// The sun's view: for every sunbeam over the ground in and round the picture, the highest slice it passes.
    sun: wgpu::TextureView,
    lamps_bind: wgpu::BindGroup,
    spread_bind: wgpu::BindGroup,
    light_bind: wgpu::BindGroup,
    blit_bind: [wgpu::BindGroup; 2],
}

pub struct Renderer {
    /// Where the camera looked in the last frame, and how far the ground has moved across the screen (`Globals::shake`).
    looked_at: Option<[f32; 2]>,
    moved: [f32; 2],
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    globals: wgpu::Buffer,
    instances: wgpu::Buffer,
    capacity: usize,
    slices_bind: wgpu::BindGroup,
    slices: wgpu::RenderPipeline,
    /// The same slices drawn from the sun (`slices.wgsl` with `Globals::ground2` set for it), depth only.
    sun_globals: wgpu::Buffer,
    sun_bind: wgpu::BindGroup,
    sun: wgpu::RenderPipeline,
    /// The plan of what can be seen (`Scene::sight`), `SIGHT_MAX` cells a side, filled from the corner.
    sight: wgpu::Texture,
    sight_view: wgpu::TextureView,
    /// The light grid as the light pass reads it (`glow::LightGrid::bytes`).
    grid: wgpu::Texture,
    grid_view: wgpu::TextureView,
    /// Solid sprites then effects, each with room for `.1` instances.
    sprite_buffers: [(wgpu::Buffer, usize); 2],
    sprites_bind: wgpu::BindGroup,
    sprite_atlas: wgpu::Texture,
    sprites: wgpu::RenderPipeline,
    /// Slices of veils, drawn in the effects pass; and the frame's instances put in order for it (solid ones first).
    veils: wgpu::RenderPipeline,
    veil_scratch: Vec<Instance>,
    effects: wgpu::RenderPipeline,
    lamps: wgpu::RenderPipeline,
    spread: wgpu::RenderPipeline,
    light: wgpu::RenderPipeline,
    /// The lamps and light passes for a frame with effects: they read the effects pass's two pictures as well.
    lamps_fx: wgpu::RenderPipeline,
    light_fx: wgpu::RenderPipeline,
    blit: Option<wgpu::RenderPipeline>,
    /// Where in the window the picture is drawn (x, y, width, height in screen px); `None` stretches it over all of it.
    pub blit_area: Option<[f32; 4]>,
    layouts: [wgpu::BindGroupLayout; 4],
    /// The colour ramps (assets.ramps) the light pass draws lit-by-normal pixels in.
    ramps: wgpu::TextureView,
    samplers: [wgpu::Sampler; 2],
    targets: Targets,
    /// Whether the last frame had an effects pass.
    fx_drawn: bool,
    /// The UI: its pipeline, the font, the quads and how many there is room for and how many to draw.
    ui: (wgpu::RenderPipeline, wgpu::BindGroup, wgpu::Buffer, usize, usize),
    /// Timestamp queries around the passes, when the adapter has them.
    timing: Option<(wgpu::QuerySet, wgpu::Buffer, wgpu::Buffer)>,
    pub max_size: u32,
    /// Ground with height (Scene::terrain), drawn first in the slices pass.
    terrain: Option<(wgpu::RenderPipeline, wgpu::BindGroup)>,
    /// The diorama lens (soft.wgsl): the picture drawn `.0` times larger and softened, into `.1`.
    soft: Option<(u32, wgpu::Texture, wgpu::TextureView, wgpu::RenderPipeline)>,
}

fn tex_entry(binding: u32, sample_type: wgpu::TextureSampleType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture { sample_type, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
        count: None,
    }
}

fn uniform_entry() -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding: 0,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
        count: None,
    }
}

fn target(format: wgpu::TextureFormat) -> Option<wgpu::ColorTargetState> {
    Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })
}

fn full_screen(
    device: &wgpu::Device, label: &str, layout: &wgpu::BindGroupLayout, module: &wgpu::ShaderModule, entry: &str, format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some(label), bind_group_layouts: &[Some(layout)], immediate_size: 0 });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(&pl),
        vertex: wgpu::VertexState { module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState { module, entry_point: Some(entry), compilation_options: Default::default(), targets: &[target(format)] }),
        multiview_mask: None,
        cache: None,
    })
}

fn colour_pass<'a>(
    encoder: &'a mut wgpu::CommandEncoder, view: &'a wgpu::TextureView, timing: &'a Option<(wgpu::QuerySet, wgpu::Buffer, wgpu::Buffer)>, slot: u32,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: None,
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: stamps(timing, slot),
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

fn stamps(timing: &Option<(wgpu::QuerySet, wgpu::Buffer, wgpu::Buffer)>, slot: u32) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
    timing.as_ref().map(|(set, _, _)| wgpu::RenderPassTimestampWrites {
        query_set: set,
        beginning_of_pass_write_index: Some(slot * 2),
        end_of_pass_write_index: Some(slot * 2 + 1),
    })
}

impl Renderer {
    pub fn new(
        adapter: &wgpu::Adapter, device: wgpu::Device, queue: wgpu::Queue, assets: &Assets, window_format: Option<wgpu::TextureFormat>, size: (u32, u32),
    ) -> Result<Self, String> {
        Self::with_lighting(adapter, device, queue, assets, window_format, size, include_str!("shaders/default.wgsl"))
    }

    /// Supply custom ground and colour functions for the light pass, as in shaders/default.wgsl.
    pub fn with_lighting(
        _adapter: &wgpu::Adapter, device: wgpu::Device, queue: wgpu::Queue, assets: &Assets, window_format: Option<wgpu::TextureFormat>, size: (u32, u32),
        lighting: &str,
    ) -> Result<Self, String> {
        let max_size = device.limits().max_texture_dimension_2d;
        if assets.atlas_h > max_size {
            return Err(format!("the atlas is {} px tall, this adapter allows {max_size}", assets.atlas_h));
        }
        let set = &assets.sprites;
        if set.atlas_w > max_size || set.atlas_h > max_size {
            return Err(format!("the sprite atlas is {} x {} px, this adapter allows {max_size}", set.atlas_w, set.atlas_h));
        }
        let float = wgpu::TextureSampleType::Float { filterable: false };
        let uint = wgpu::TextureSampleType::Uint;
        let bgl = |label: &str, entries: &[wgpu::BindGroupLayoutEntry]| device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries });
        let slices_layout = bgl("slices", &[uniform_entry(), tex_entry(1, float), tex_entry(2, float), tex_entry(3, uint)]);
        let lamps_layout = bgl("lamps", &[tex_entry(2, uint), tex_entry(5, float)]);
        let spread_layout = bgl("spread", &[tex_entry(3, uint)]);
        let light_layout = bgl("light", &[uniform_entry(), tex_entry(1, float), tex_entry(2, uint), tex_entry(3, uint), tex_entry(4, float), tex_entry(5, float), tex_entry(6, float), tex_entry(7, wgpu::TextureSampleType::Depth), tex_entry(8, uint), tex_entry(9, float)]);
        let blit_layout = bgl(
            "blit",
            &[
                tex_entry(0, wgpu::TextureSampleType::Float { filterable: true }),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        );

        let slices_module = device.create_shader_module(wgpu::include_wgsl!("shaders/slices.wgsl"));
        let light_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Lighting and landscapes"),
            source: wgpu::ShaderSource::Wgsl(format!("{}\n{}", include_str!("shaders/light.wgsl"), lighting).into()),
        });
        let blit_module = device.create_shader_module(wgpu::include_wgsl!("shaders/blit.wgsl"));

        let attributes = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x4, 3 => Float32x4, 4 => Uint16x4, 5 => Sint16x4];
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("slices"), bind_group_layouts: &[Some(&slices_layout)], immediate_size: 0 });
        let slices = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("slices"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &slices_module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Instance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &attributes,
                })],
            },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &slices_module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[target(COLOUR), target(INFO)],
            }),
            multiview_mask: None,
            cache: None,
        });
        let sun = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sun"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &slices_module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Instance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &attributes,
                })],
            },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState { module: &slices_module, entry_point: Some("fs_sun"), compilation_options: Default::default(), targets: &[] }),
            multiview_mask: None,
            cache: None,
        });
        // Flat sprites share the slices' bind group layout (globals + an atlas) and differ in what they write:
        // solid ones colour, info and depth like a slice; effects two blended pictures, reading depth only.
        let sprites_module = device.create_shader_module(wgpu::include_wgsl!("shaders/sprites.wgsl"));
        let sprite_attributes = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x4, 2 => Uint16x4, 3 => Sint16x4, 4 => Unorm8x4, 5 => Unorm8x4];
        let blended = |blend| Some(wgpu::ColorTargetState { format: COLOUR, blend: Some(blend), write_mask: wgpu::ColorWrites::ALL });
        let adding = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add };
        let sprite_pipeline = |label: &str, entry: &str, write_depth: bool, targets: &[Option<wgpu::ColorTargetState>]| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pl),
                vertex: wgpu::VertexState {
                    module: &sprites_module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<SpriteInstance>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &sprite_attributes,
                    })],
                },
                primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(write_depth),
                    depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState { module: &sprites_module, entry_point: Some(entry), compilation_options: Default::default(), targets }),
                multiview_mask: None,
                cache: None,
            })
        };
        // Veils (slices.wgsl fs_veil): slices drawn into the effects pictures, blended, reading depth only.
        let veils = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("veils"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &slices_module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Instance>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes: &attributes })],
            },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &slices_module,
                entry_point: Some("fs_veil"),
                compilation_options: Default::default(),
                targets: &[blended(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), blended(wgpu::BlendState { color: adding, alpha: adding })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let sprites = sprite_pipeline("sprites", "fs_solid", true, &[target(COLOUR), target(INFO)]);
        let effects = sprite_pipeline(
            "effects",
            "fs_fx",
            false,
            &[blended(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), blended(wgpu::BlendState { color: adding, alpha: adding })],
        );
        let lamps = full_screen(&device, "lamps", &lamps_layout, &light_module, "fs_lamps", LAMPS);
        let spread = full_screen(&device, "spread", &spread_layout, &light_module, "fs_spread", LAMPS);
        let light = full_screen(&device, "light", &light_layout, &light_module, "fs_light", COLOUR);
        let lamps_fx = full_screen(&device, "lamps fx", &lamps_layout, &light_module, "fs_lamps_fx", LAMPS);
        let light_fx = full_screen(&device, "light fx", &light_layout, &light_module, "fs_light_fx", COLOUR);
        let blit = window_format.map(|f| full_screen(&device, "blit", &blit_layout, &blit_module, "fs", f));

        let atlas = device.create_texture_with_data(
            &queue,
            &wgpu::TextureDescriptor {
                label: Some("atlas"),
                size: wgpu::Extent3d { width: ATLAS_W, height: assets.atlas_h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &assets.atlas,
        );
        let plain_texture = |label: &str, w: u32, h: u32, data: &[u8]| {
            device.create_texture_with_data(
                &queue,
                &wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                },
                wgpu::util::TextureDataOrder::LayerMajor,
                data,
            )
        };
        let normals = plain_texture("normals", ATLAS_W, assets.atlas_h, &assets.normals);
        // the ramps, one a row; row 0 is unused (ramp numbers start at 1)
        let mut ramp_px = vec![0u8; 4 * 4];
        for r in &assets.ramps {
            for c in r {
                ramp_px.extend_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
        let ramps = plain_texture("ramps", 4, assets.ramps.len() as u32 + 1, &ramp_px).create_view(&Default::default());
        let no_normals = plain_texture("no normals", 1, 1, &[0, 0, 0, 0]);
        let sight = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("sight"),
            size: wgpu::Extent3d { width: crate::scene::SIGHT_MAX, height: crate::scene::SIGHT_MAX, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rg8Uint,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let sight_view = sight.create_view(&Default::default());
        let grid = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("light grid"),
            size: wgpu::Extent3d { width: (crate::glow::N * crate::glow::LAYERS) as u32, height: crate::glow::N as u32, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let grid_view = grid.create_view(&Default::default());
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: std::mem::size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let slices_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("slices"),
            layout: &slices_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&atlas.create_view(&Default::default())) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&normals.create_view(&Default::default())) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&sight_view) },
            ],
        });
        let sun_globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sun globals"),
            size: std::mem::size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sun_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sun"),
            layout: &slices_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: sun_globals.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&atlas.create_view(&Default::default())) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&normals.create_view(&Default::default())) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&sight_view) },
            ],
        });
        let sprite_atlas = device.create_texture_with_data(
            &queue,
            &wgpu::TextureDescriptor {
                label: Some("sprite atlas"),
                size: wgpu::Extent3d { width: set.atlas_w, height: set.atlas_h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &set.atlas,
        );
        let sprites_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sprites"),
            layout: &slices_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&sprite_atlas.create_view(&Default::default())) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&no_normals.create_view(&Default::default())) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&sight_view) },
            ],
        });
        let sprite_buffers = [(Self::sprite_buffer(&device, 1 << 10), 1 << 10), (Self::sprite_buffer(&device, 1 << 12), 1 << 12)];
        let sampler = |filter| {
            device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: filter, min_filter: filter, ..Default::default() })
        };
        let samplers = [sampler(wgpu::FilterMode::Nearest), sampler(wgpu::FilterMode::Linear)];
        let capacity = 1 << 16;
        let instances = Self::instance_buffer(&device, capacity);
        let timing = device.features().contains(wgpu::Features::TIMESTAMP_QUERY).then(|| {
            let set = device.create_query_set(&wgpu::QuerySetDescriptor { label: None, ty: wgpu::QueryType::Timestamp, count: PASSES as u32 * 2 });
            let buffer = |usage| device.create_buffer(&wgpu::BufferDescriptor { label: None, size: PASSES as u64 * 16, usage, mapped_at_creation: false });
            (set, buffer(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC), buffer(wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ))
        });
        let ui = {
            let (w, h) = crate::ui::FONT_SIZE;
            let extent = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
            let font = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("font"),
                size: extent,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &font, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                &crate::ui::font_picture(),
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w), rows_per_image: Some(h) },
                extent,
            );
            let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("ui"),
                entries: &[uniform_entry(), tex_entry(1, wgpu::TextureSampleType::Float { filterable: false })],
            });
            let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ui"),
                layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&font.create_view(&Default::default())) },
                ],
            });
            let module = device.create_shader_module(wgpu::include_wgsl!("shaders/ui.wgsl"));
            let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("ui"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
            let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("ui"),
                layout: Some(&pl),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<crate::ui::UiQuad>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Unorm8x4],
                    })],
                },
                primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format: COLOUR, blend: Some(wgpu::BlendState::ALPHA_BLENDING), write_mask: wgpu::ColorWrites::COLOR })],
                }),
                multiview_mask: None,
                cache: None,
            });
            (pipeline, bind, Self::ui_buffer(&device, 1024), 1024, 0)
        };
        let layouts = [lamps_layout, spread_layout, light_layout, blit_layout];
        let targets = Self::targets(&device, &layouts, &globals, &samplers, &ramps, &sight_view, &grid_view, size);
        Ok(Renderer {
            device,
            queue,
            globals,
            instances,
            capacity,
            slices_bind,
            slices,
            sun_globals,
            sun_bind,
            sun,
            sight,
            sight_view,
            grid,
            grid_view,
            sprite_buffers,
            sprites_bind,
            sprite_atlas,
            sprites,
            veils,
            veil_scratch: Vec::new(),
            effects,
            lamps,
            spread,
            light,
            lamps_fx,
            light_fx,
            blit,
            blit_area: None,
            layouts,
            samplers,
            ramps,
            targets,
            fx_drawn: false,
            looked_at: None,
            moved: [0.0; 2],
            ui,
            timing,
            max_size,
            terrain: None,
            soft: None,
        })
    }

    fn ui_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ui"),
            size: (capacity * std::mem::size_of::<crate::ui::UiQuad>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// The UI every frame from now on is drawn with, over the finished picture; an empty list for none.
    pub fn set_ui(&mut self, quads: &[crate::ui::UiQuad]) {
        if quads.len() > self.ui.3 {
            self.ui.3 = quads.len().next_power_of_two();
            self.ui.2 = Self::ui_buffer(&self.device, self.ui.3);
        }
        self.queue.write_buffer(&self.ui.2, 0, bytemuck::cast_slice(quads));
        self.ui.4 = quads.len();
    }

    /// Stream one RGBA frame from a CPU sheet into an existing flat sprite cell.
    /// No new GPU allocations or pipeline changes. The destination belongs to the caller.
    pub fn write_sprite_cell(&self, cell: [u16; 4], rgba: &[u8], stride: u32) {
        let [x, y, width, height] = cell.map(u32::from);
        assert!(width > 0 && height > 0 && stride >= width * 4);
        assert!(x + width <= self.sprite_atlas.width() && y + height <= self.sprite_atlas.height());
        let bytes = (height as usize - 1) * stride as usize + width as usize * 4;
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.sprite_atlas,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            &rgba[..bytes],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(stride),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    }

    fn sprite_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sprites"),
            size: (capacity * std::mem::size_of::<SpriteInstance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    fn instance_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("instances"),
            size: (capacity * std::mem::size_of::<Instance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    fn targets(
        device: &wgpu::Device, layouts: &[wgpu::BindGroupLayout; 4], globals: &wgpu::Buffer, samplers: &[wgpu::Sampler; 2], ramps: &wgpu::TextureView,
        sight: &wgpu::TextureView, grid: &wgpu::TextureView, size: (u32, u32),
    ) -> Targets {
        let make = |label: &str, format, w: u32, h: u32, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        let drawn = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let (w, h) = size;
        let (sw, sh) = (w.div_ceil(8), h.div_ceil(8));
        let view = |t: &wgpu::Texture| t.create_view(&Default::default());
        let colour = view(&make("colour", COLOUR, w, h, drawn));
        let info = view(&make("info", INFO, w, h, drawn));
        let depth = view(&make("depth", DEPTH, w, h, wgpu::TextureUsages::RENDER_ATTACHMENT));
        let lamps = view(&make("lamps", LAMPS, sw, sh, drawn));
        let spread = view(&make("spread", LAMPS, sw, sh, drawn));
        let fx = view(&make("fx", COLOUR, w, h, drawn));
        let glow = view(&make("glow", COLOUR, w, h, drawn));
        let (mw, mh) = sun_map_size(size);
        let sun = view(&make("sun", DEPTH, mw, mh, drawn));
        let uniform = wgpu::BindGroupEntry { binding: 0, resource: globals.as_entire_binding() };
        let picture = make("picture", COLOUR, w, h, drawn | wgpu::TextureUsages::COPY_SRC);
        let picture_view = view(&picture);
        fn tex(binding: u32, v: &wgpu::TextureView) -> wgpu::BindGroupEntry<'_> {
            wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(v) }
        }
        let bind = |layout: &wgpu::BindGroupLayout, entries: &[wgpu::BindGroupEntry]| device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout, entries });
        let lamps_bind = bind(&layouts[0], &[tex(2, &info), tex(5, &glow)]);
        let spread_bind = bind(&layouts[1], &[tex(3, &lamps)]);
        let light_bind = bind(&layouts[2], &[uniform, tex(1, &colour), tex(2, &info), tex(3, &spread), tex(4, &fx), tex(5, &glow), tex(6, ramps), tex(7, &sun), tex(8, sight), tex(9, grid)]);
        let blit = |s: &wgpu::Sampler| bind(&layouts[3], &[tex(0, &picture_view), wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(s) }]);
        let blit_bind = [blit(&samplers[0]), blit(&samplers[1])];
        Targets { size, colour, info, depth, lamps, spread, fx, glow, picture, picture_view, sun, lamps_bind, spread_bind, light_bind, blit_bind }
    }

    /// Turns the diorama lens on: the finished picture is also drawn `scale` times larger and softened (tilt-shift
    /// blur toward the top and bottom, bloom), and `read_picture` gives that one. Call again after a resize.
    pub fn set_soft(&mut self, scale: u32) {
        let (w, h) = self.targets.size;
        let tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("soft"),
            size: wgpu::Extent3d { width: w * scale, height: h * scale, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: COLOUR,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = tex.create_view(&Default::default());
        let module = self.device.create_shader_module(wgpu::include_wgsl!("shaders/soft.wgsl"));
        let pipeline = full_screen(&self.device, "soft", &self.layouts[3], &module, "fs", COLOUR);
        self.soft = Some((scale, tex, view, pipeline));
    }

    /// Size of the picture `read_picture` gives: the low-res one, or the softened larger one.
    pub fn picture_size(&self) -> (u32, u32) {
        let (w, h) = self.targets.size;
        let k = self.soft.as_ref().map_or(1, |s| s.0);
        (w * k, h * k)
    }

    /// Size of the low-res picture.
    pub fn size(&self) -> (u32, u32) {
        self.targets.size
    }

    /// Uploads a scene's terrain; it is drawn under everything from the next frame on.
    pub fn set_terrain(&mut self, t: &crate::scene::Terrain) {
        use wgpu::util::DeviceExt;
        let device = &self.device;
        let texture = |label: &str, format: wgpu::TextureFormat, data: &[u8]| {
            device
                .create_texture_with_data(
                    &self.queue,
                    &wgpu::TextureDescriptor {
                        label: Some(label),
                        size: wgpu::Extent3d { width: t.cols, height: t.rows, depth_or_array_layers: 1 },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format,
                        usage: wgpu::TextureUsages::TEXTURE_BINDING,
                        view_formats: &[],
                        texture_binding_view_dimension: None,
                    },
                    wgpu::util::TextureDataOrder::LayerMajor,
                    data,
                )
                .create_view(&Default::default())
        };
        let heights: Vec<f32> = t.height.iter().flat_map(|h| [h[0], h[1], 0.0, 0.0]).collect();
        let height = texture("terrain heights", wgpu::TextureFormat::Rgba32Float, bytemuck::cast_slice(&heights));
        let cover = texture("terrain cover", wgpu::TextureFormat::Rgba8Uint, bytemuck::cast_slice(&t.cover));
        let top = t.height.iter().fold(0f32, |a, h| a.max(h[0]).max(h[1]));
        let params = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("terrain"),
            contents: bytemuck::cast_slice(&[t.cell, top, t.cols as f32, t.rows as f32]),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let float = wgpu::TextureSampleType::Float { filterable: false };
        let mut params_entry = uniform_entry();
        params_entry.binding = 4;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("terrain"),
            entries: &[uniform_entry(), tex_entry(1, float), tex_entry(2, wgpu::TextureSampleType::Uint), tex_entry(3, float), params_entry],
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("terrain"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.globals.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&height) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&cover) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&self.ramps) },
                wgpu::BindGroupEntry { binding: 4, resource: params.as_entire_binding() },
            ],
        });
        let module = device.create_shader_module(wgpu::include_wgsl!("shaders/terrain.wgsl"));
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("terrain"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("terrain"),
            layout: Some(&pl),
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[target(COLOUR), target(INFO)] }),
            multiview_mask: None,
            cache: None,
        });
        self.terrain = Some((pipeline, bind));
    }

    /// The plan of what can be seen this frame (see `Scene::sight`); `Globals::sight` says whether it is used.
    pub fn set_sight(&mut self, s: &crate::scene::Sight) {
        let (w, h) = (s.cols.min(crate::scene::SIGHT_MAX), s.rows.min(crate::scene::SIGHT_MAX));
        if w == 0 || h == 0 || s.cells.len() < (s.cols * s.rows) as usize {
            return;
        }
        let mut rows = Vec::with_capacity((w * h * 2) as usize);
        for y in 0..h {
            for x in 0..w {
                rows.extend_from_slice(&s.cells[(y * s.cols + x) as usize]);
            }
        }
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &self.sight, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            &rows,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 2), rows_per_image: Some(h) },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
    }

    /// The light grid this frame (`glow::LightGrid::bytes`); `Globals::grid` says whether it is used.
    pub fn set_light_grid(&mut self, bytes: &[u8]) {
        let (w, h) = ((crate::glow::N * crate::glow::LAYERS) as u32, crate::glow::N as u32);
        if bytes.len() != (w * h * 4) as usize {
            return;
        }
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &self.grid, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            bytes,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
    }

    pub fn resize(&mut self, size: (u32, u32)) {
        let size = (size.0.clamp(1, self.max_size), size.1.clamp(1, self.max_size));
        if size != self.targets.size {
            self.targets = Self::targets(&self.device, &self.layouts, &self.globals, &self.samplers, &self.ramps, &self.sight_view, &self.grid_view, size);
        }
    }

    /// Draws one frame into the low-res picture and, when `window` is given, stretches it over that view.
    /// `sprites` are the solid flat sprites and blob shadows, `effects` the blended ones, drawn in the order given.
    pub fn draw(
        &mut self, globals: &Globals, instances: &[Instance], sprites: &[SpriteInstance], effects: &[SpriteInstance], window: Option<(&wgpu::TextureView, bool)>,
    ) {
        // veils (flash bits all set: ObjectDef::veil) are drawn after everything solid, in the effects pass
        let veiled = |i: &Instance| (i.misc[3] as u16 >> 9) & 63 == 63;
        let n_veils = instances.iter().filter(|i| veiled(i)).count();
        let mut scratch = std::mem::take(&mut self.veil_scratch);
        scratch.clear();
        let instances: &[Instance] = if n_veils == 0 {
            instances
        } else {
            scratch.extend(instances.iter().filter(|i| !veiled(i)));
            scratch.extend(instances.iter().filter(|i| veiled(i)));
            &scratch
        };
        let n_solid = (instances.len() - n_veils) as u32;
        let fx_any = !effects.is_empty() || n_veils > 0;
        self.fx_drawn = fx_any;
        // The dither pattern moves with the ground. How far that went is added up move by move, so that a camera that
        // turns does so about the middle of the picture and not about a corner of the world far away.
        let [x, y, c, s] = globals.cam;
        let (dx, dy) = self.looked_at.map_or((0.0, 0.0), |[a, b]| (x - a, y - b));
        self.looked_at = Some([x, y]);
        self.moved[0] = (self.moved[0] + dx * c - dy * s).rem_euclid(1024.0);
        self.moved[1] = (self.moved[1] + (dx * s + dy * c) * globals.view[2]).rem_euclid(1024.0);
        let mut globals = *globals;
        [globals.shake[2], globals.shake[3]] = self.moved;
        self.queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&globals));
        if instances.len() > self.capacity {
            self.capacity = instances.len().next_power_of_two();
            self.instances = Self::instance_buffer(&self.device, self.capacity);
        }
        self.queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(instances));
        for ((buffer, capacity), list) in self.sprite_buffers.iter_mut().zip([sprites, effects]) {
            if list.len() > *capacity {
                *capacity = list.len().next_power_of_two();
                *buffer = Self::sprite_buffer(&self.device, *capacity);
            }
            self.queue.write_buffer(buffer, 0, bytemuck::cast_slice(list));
        }

        // The sun's view: the ground from straight above round the camera, a texel a world px, every slice slid
        // along the sunbeams by its height (slices.wgsl). Cleared to nothing when there is no sun to cast.
        let size = sun_map_size(self.targets.size);
        let way = {
            let flat = (globals.light[0] * globals.light[0] + globals.light[1] * globals.light[1]).sqrt();
            if globals.light[3] > 0.5 && flat >= 0.05 && globals.view[3] > 0.0 {
                let tan_up = (globals.view[3] / flat).max(0.17);
                Some([-globals.light[0] / flat / tan_up, -globals.light[1] / flat / tan_up])
            } else {
                None
            }
        };
        if let Some(way) = way {
            let mut sun = globals;
            sun.view = [size.0 as f32, size.1 as f32, 1.0, globals.view[3]];
            sun.shake = [0.0; 4];
            sun.wind2[2] = 0.0;
            sun.wind2[3] = 0.0;
            sun.ground2 = [way[0], way[1], 1.0, 0.0];
            self.queue.write_buffer(&self.sun_globals, 0, bytemuck::bytes_of(&sun));
        }
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let t = &self.targets;
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("sun"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &t.sun,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if way.is_some() && n_solid > 0 {
                pass.set_pipeline(&self.sun);
                pass.set_bind_group(0, &self.sun_bind, &[]);
                pass.set_vertex_buffer(0, self.instances.slice(..));
                pass.draw(0..4, 0..n_solid);
            }
        }
        {
            let clear = wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("slices"),
                color_attachments: &[
                    Some(wgpu::RenderPassColorAttachment { view: &t.colour, depth_slice: None, resolve_target: None, ops: clear }),
                    Some(wgpu::RenderPassColorAttachment { view: &t.info, depth_slice: None, resolve_target: None, ops: clear }),
                ],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &t.depth,
                    // the depth is kept only when an effects pass is coming to test against it
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: if fx_any { wgpu::StoreOp::Store } else { wgpu::StoreOp::Discard } }),
                    stencil_ops: None,
                }),
                timestamp_writes: stamps(&self.timing, 0),
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if let Some((pipeline, bind)) = &self.terrain {
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, bind, &[]);
                pass.draw(0..3, 0..1);
            }
            if n_solid > 0 {
                pass.set_pipeline(&self.slices);
                pass.set_bind_group(0, &self.slices_bind, &[]);
                pass.set_vertex_buffer(0, self.instances.slice(..));
                pass.draw(0..4, 0..n_solid);
            }
            if !sprites.is_empty() {
                pass.set_pipeline(&self.sprites);
                pass.set_bind_group(0, &self.sprites_bind, &[]);
                pass.set_vertex_buffer(0, self.sprite_buffers[0].0.slice(..));
                pass.draw(0..4, 0..sprites.len() as u32);
            }
        }
        if fx_any {
            let clear = wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("effects"),
                color_attachments: &[
                    Some(wgpu::RenderPassColorAttachment { view: &t.fx, depth_slice: None, resolve_target: None, ops: clear }),
                    Some(wgpu::RenderPassColorAttachment { view: &t.glow, depth_slice: None, resolve_target: None, ops: clear }),
                ],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &t.depth,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Discard }),
                    stencil_ops: None,
                }),
                timestamp_writes: stamps(&self.timing, 4),
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if n_veils > 0 {
                pass.set_pipeline(&self.veils);
                pass.set_bind_group(0, &self.slices_bind, &[]);
                pass.set_vertex_buffer(0, self.instances.slice(..));
                pass.draw(0..4, n_solid..n_solid + n_veils as u32);
            }
            if !effects.is_empty() {
                pass.set_pipeline(&self.effects);
                pass.set_bind_group(0, &self.sprites_bind, &[]);
                pass.set_vertex_buffer(0, self.sprite_buffers[1].0.slice(..));
                pass.draw(0..4, 0..effects.len() as u32);
            }
        }
        for (slot, view, pipeline, bind) in [
            (1, &t.lamps, if self.fx_drawn { &self.lamps_fx } else { &self.lamps }, &t.lamps_bind),
            (2, &t.spread, &self.spread, &t.spread_bind),
            (3, &t.picture_view, if self.fx_drawn { &self.light_fx } else { &self.light }, &t.light_bind),
        ] {
            let mut pass = colour_pass(&mut encoder, view, &self.timing, slot);
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, bind, &[]);
            pass.draw(0..3, 0..1);
        }
        if self.ui.4 > 0 {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ui"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &t.picture_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.ui.0);
            pass.set_bind_group(0, &self.ui.1, &[]);
            pass.set_vertex_buffer(0, self.ui.2.slice(..));
            pass.draw(0..4, 0..self.ui.4 as u32);
        }
        if let Some((_, _, view, pipeline)) = &self.soft {
            let mut pass = colour_pass(&mut encoder, view, &None, 0);
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &t.blit_bind[1], &[]);
            pass.draw(0..3, 0..1);
        }
        if let (Some((view, smooth)), Some(blit)) = (window, &self.blit) {
            let mut pass = colour_pass(&mut encoder, view, &None, 0);
            pass.set_pipeline(blit);
            if let Some([x, y, w, h]) = self.blit_area {
                pass.set_viewport(x, y, w, h, 0.0, 1.0);
            }
            pass.set_bind_group(0, &t.blit_bind[smooth as usize], &[]);
            pass.draw(0..3, 0..1);
        }
        if let Some((set, resolve, read)) = &self.timing {
            // the effects pass has the last two queries; a frame without one leaves them unwritten and unread
            let passes = if self.fx_drawn { PASSES } else { PASSES - 1 } as u32;
            encoder.resolve_query_set(set, 0..passes * 2, resolve, 0);
            encoder.copy_buffer_to_buffer(resolve, 0, read, 0, passes as u64 * 16);
        }
        self.queue.submit([encoder.finish()]);
        self.veil_scratch = scratch;
    }

    /// Blocks until the GPU has finished everything submitted so far.
    pub fn wait(&self) {
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
    }

    /// Milliseconds the GPU spent in the slices (with the solid sprites), lamps, spread, light and effects passes
    /// of the last frame; 0 for effects when there were none. Blocks.
    pub fn pass_times(&self) -> Option<[f32; PASSES]> {
        let (_, _, read) = self.timing.as_ref()?;
        read.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        self.wait();
        let mut out = [0f32; PASSES];
        {
            let view = read.slice(..).get_mapped_range().expect("timing buffer is mapped");
            let ticks: &[u64] = bytemuck::cast_slice(&view);
            let ns = self.queue.get_timestamp_period();
            let passes = if self.fx_drawn { PASSES } else { PASSES - 1 };
            for (n, o) in out.iter_mut().enumerate().take(passes) {
                *o = ticks[n * 2 + 1].wrapping_sub(ticks[n * 2]) as f32 * ns / 1e6;
            }
        }
        read.unmap();
        Some(out)
    }

    /// The finished low-res picture as RGBA bytes. Blocks.
    pub fn read_picture(&self) -> Vec<u8> {
        let (w, h) = self.picture_size();
        let texture = self.soft.as_ref().map_or(&self.targets.picture, |s| &s.1);
        let stride = (w * 4).div_ceil(256) * 256;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (stride * h) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo { buffer: &buffer, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: Some(h) } },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        self.queue.submit([encoder.finish()]);
        buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        self.wait();
        let view = buffer.slice(..).get_mapped_range().expect("picture buffer is mapped");
        let mut out = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h as usize {
            out.extend_from_slice(&view[y * stride as usize..y * stride as usize + (w * 4) as usize]);
        }
        out
    }
}

pub fn write_png(path: &std::path::Path, rgba: &[u8], w: u32, h: u32) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let file = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), w, h);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(rgba).map_err(|e| e.to_string())
}
