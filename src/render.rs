use std::collections::HashMap;

use bevy::prelude::*;
use citro3d::attrib;
use citro3d::buffer;
use citro3d::macros::include_shader;
use citro3d::math::{ClipPlanes, Matrix4, Projection};
use citro3d::shader;
use citro3d::texenv;
use citro3d::texture;
use citro3d::uniform::Index;

static COLOR_SHADER_BYTES: &[u8] = include_shader!("shader/vshader.pica");
static TEXTURED_SHADER_BYTES: &[u8] = include_shader!("shader/vshader_textured.pica");

// --- Vertex types ---

#[repr(C)]
#[derive(Copy, Clone)]
pub struct ColorVertex {
    pub pos: [f32; 3],
    pub color: [f32; 3],
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct TexturedVertex {
    pub pos: [f32; 3],
    pub tex_coord: [f32; 2],
}

// --- Components ---

/// Handle to a loaded texture.
#[derive(Component, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct TextureHandle(pub u32);

/// A textured sprite. Requires TextureHandle + Transform.
#[derive(Component, Debug)]
pub struct Sprite {
    pub width: f32,
    pub height: f32,
    /// UV rect: [u_min, v_min, u_max, v_max]. Default [0,0,1,1] = full texture.
    pub uv: [f32; 4],
}

impl Default for Sprite {
    fn default() -> Self {
        Self {
            width: 32.0,
            height: 32.0,
            uv: [0.0, 0.0, 1.0, 1.0],
        }
    }
}

/// A colored rectangle (no texture). Requires Transform.
#[derive(Component, Debug)]
pub struct ColorRect {
    pub width: f32,
    pub height: f32,
    pub color: [f32; 3],
}

// --- Draw batches ---

pub enum DrawBatch {
    Textured {
        texture_handle: TextureHandle,
        buf_info: buffer::Info,
    },
    Colored {
        buf_info: buffer::Info,
    },
}

// --- Texture storage ---

pub struct TextureStorage {
    textures: HashMap<TextureHandle, texture::Texture>,
    next_id: u32,
}

impl TextureStorage {
    pub fn new() -> Self {
        Self {
            textures: HashMap::new(),
            next_id: 0,
        }
    }

    /// Load a .t3d texture file from the given path. Returns a handle.
    pub fn load_t3d(&mut self, path: &str) -> TextureHandle {
        let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("failed to read {path}: {e}"));
        let t3d = texture::Tex3DSTexture::new(&bytes, false)
            .unwrap_or_else(|| panic!("failed to parse {path}"));
        let mut tex = t3d.into_texture();
        tex.set_filter(texture::Filter::Nearest, texture::Filter::Nearest);
        let handle = TextureHandle(self.next_id);
        self.next_id += 1;
        self.textures.insert(handle, tex);
        handle
    }

    pub fn get(&self, handle: &TextureHandle) -> Option<&texture::Texture> {
        self.textures.get(handle)
    }
}

// --- GPU resources ---

pub struct GpuResources {
    // Color pipeline
    pub _color_shader_lib: shader::Library,
    pub color_program: shader::Program,
    pub color_attr_info: attrib::Info,
    pub color_texenv: texenv::TexEnv,
    pub color_projection_idx: Index,

    // Textured pipeline
    pub _textured_shader_lib: shader::Library,
    pub textured_program: shader::Program,
    pub textured_attr_info: attrib::Info,
    pub textured_texenv: texenv::TexEnv,
    pub textured_projection_idx: Index,

    // Orthographic projection
    pub projection: Matrix4,

    // Per-frame draw data
    pub draw_batches: Vec<DrawBatch>,
}

fn setup_gpu_resources(world: &mut World) {
    // Color shader pipeline
    let color_shader_lib = shader::Library::from_bytes(COLOR_SHADER_BYTES).unwrap();
    let color_vertex = color_shader_lib.get(0).unwrap();
    let color_program = shader::Program::new(color_vertex).unwrap();
    let color_projection_idx = color_program.get_uniform("projection").unwrap();

    let mut color_attr_info = attrib::Info::new();
    color_attr_info
        .add_loader(attrib::Register::V0, attrib::Format::Float, 3)
        .unwrap(); // pos
    color_attr_info
        .add_loader(attrib::Register::V1, attrib::Format::Float, 3)
        .unwrap(); // color

    let color_texenv = texenv::TexEnv::new()
        .src(texenv::Mode::BOTH, texenv::Source::PrimaryColor, None, None)
        .func(texenv::Mode::BOTH, texenv::CombineFunc::Replace);

    // Textured shader pipeline
    let textured_shader_lib = shader::Library::from_bytes(TEXTURED_SHADER_BYTES).unwrap();
    let textured_vertex = textured_shader_lib.get(0).unwrap();
    let textured_program = shader::Program::new(textured_vertex).unwrap();
    let textured_projection_idx = textured_program.get_uniform("projection").unwrap();

    let mut textured_attr_info = attrib::Info::new();
    textured_attr_info
        .add_loader(attrib::Register::V0, attrib::Format::Float, 3)
        .unwrap(); // pos
    textured_attr_info
        .add_loader(attrib::Register::V1, attrib::Format::Float, 2)
        .unwrap(); // texcoord

    let textured_texenv = texenv::TexEnv::new()
        .src(
            texenv::Mode::BOTH,
            texenv::Source::Texture0,
            None,
            None,
        )
        .func(texenv::Mode::BOTH, texenv::CombineFunc::Replace);

    // Orthographic projection for 400x240 top screen
    // OrthoTilt (default Rotated) handles 3DS screen rotation.
    // X range = physical short axis (240), Y range = physical long axis (400).
    // User-facing: x=0..400 (screen width), y=0..240 (screen height).
    let projection: Matrix4 = Projection::orthographic(
        0.0..240.0,
        0.0..400.0,
        ClipPlanes {
            near: 0.0,
            far: 100.0,
        },
    )
    .into();

    world.insert_non_send_resource(GpuResources {
        _color_shader_lib: color_shader_lib,
        color_program,
        color_attr_info,
        color_texenv,
        color_projection_idx,
        _textured_shader_lib: textured_shader_lib,
        textured_program,
        textured_attr_info,
        textured_texenv,
        textured_projection_idx,
        projection,
        draw_batches: Vec::new(),
    });

    if world.get_non_send_resource::<TextureStorage>().is_none() {
        world.insert_non_send_resource(TextureStorage::new());
    }
}

// --- Batch preparation system ---

enum Drawable {
    Textured {
        sprite: Sprite,
        tex: TextureHandle,
        z: f32,
        transform: Transform,
    },
    Colored {
        rect: ColorRect,
        z: f32,
        transform: Transform,
    },
}

fn prepare_sprite_batches(
    mut gpu: NonSendMut<GpuResources>,
    tex_storage: NonSend<TextureStorage>,
    textured_query: Query<(&Sprite, &TextureHandle, &Transform)>,
    colored_query: Query<(&ColorRect, &Transform)>,
) {
    gpu.draw_batches.clear();
    let _ = &tex_storage;

    // Collect all drawables into one list
    let mut drawables: Vec<Drawable> = Vec::new();

    for (sprite, tex, transform) in textured_query.iter() {
        drawables.push(Drawable::Textured {
            sprite: Sprite { width: sprite.width, height: sprite.height, uv: sprite.uv },
            tex: *tex,
            z: transform.translation.z,
            transform: *transform,
        });
    }

    for (rect, transform) in colored_query.iter() {
        drawables.push(Drawable::Colored {
            rect: ColorRect { width: rect.width, height: rect.height, color: rect.color },
            z: transform.translation.z,
            transform: *transform,
        });
    }

    // Sort by z (most negative = drawn first = furthest back)
    drawables.sort_by(|a, b| {
        let za = match a { Drawable::Textured { z, .. } | Drawable::Colored { z, .. } => *z };
        let zb = match b { Drawable::Textured { z, .. } | Drawable::Colored { z, .. } => *z };
        za.partial_cmp(&zb).unwrap()
    });

    // Emit batches in sorted order
    for drawable in &drawables {
        match drawable {
            Drawable::Textured { sprite, tex, transform, .. } => {
                let mut verts: Vec<TexturedVertex> = Vec::new();
                emit_textured_quad(&mut verts, sprite, transform);
                flush_textured_batch(&mut gpu, *tex, &verts);
            }
            Drawable::Colored { rect, transform, .. } => {
                let mut verts: Vec<ColorVertex> = Vec::new();
                emit_colored_quad(&mut verts, rect, transform);
                flush_colored_batch(&mut gpu, &verts);
            }
        }
    }
}

fn emit_textured_quad(verts: &mut Vec<TexturedVertex>, sprite: &Sprite, transform: &Transform) {
    let hw = sprite.width * transform.scale.x * 0.5;
    let hh = sprite.height * transform.scale.y * 0.5;
    // OrthoTilt: physical_x = user_y, physical_y = user_x
    // width maps to screen-width (physical Y axis), height maps to screen-height (physical X axis)
    let px = transform.translation.y;
    let py = transform.translation.x;
    let z = transform.translation.z;
    let [u0, v0, u1, v1] = sprite.uv;

    let positions = [
        [px - hh, py - hw, z],
        [px + hh, py - hw, z],
        [px + hh, py + hw, z],
        [px - hh, py - hw, z],
        [px + hh, py + hw, z],
        [px - hh, py + hw, z],
    ];
    let uvs = [
        [u0, v0],
        [u1, v0],
        [u1, v1],
        [u0, v0],
        [u1, v1],
        [u0, v1],
    ];
    for i in 0..6 {
        verts.push(TexturedVertex {
            pos: positions[i],
            tex_coord: uvs[i],
        });
    }
}

fn emit_colored_quad(verts: &mut Vec<ColorVertex>, rect: &ColorRect, transform: &Transform) {
    let hw = rect.width * transform.scale.x * 0.5;
    let hh = rect.height * transform.scale.y * 0.5;
    // Swap x/y for OrthoTilt rotation
    let px = transform.translation.y;
    let py = transform.translation.x;
    let z = transform.translation.z;
    let c = rect.color;

    let positions = [
        [px - hh, py - hw, z],
        [px + hh, py - hw, z],
        [px + hh, py + hw, z],
        [px - hh, py - hw, z],
        [px + hh, py + hw, z],
        [px - hh, py + hw, z],
    ];
    for pos in &positions {
        verts.push(ColorVertex { pos: *pos, color: c });
    }
}

fn flush_textured_batch(gpu: &mut GpuResources, tex: TextureHandle, verts: &[TexturedVertex]) {
    let vbo = buffer::Buffer::new(verts);
    let mut buf_info = buffer::Info::new();
    buf_info
        .add(vbo, gpu.textured_attr_info.permutation())
        .unwrap();
    gpu.draw_batches.push(DrawBatch::Textured {
        texture_handle: tex,
        buf_info,
    });
}

fn flush_colored_batch(gpu: &mut GpuResources, verts: &[ColorVertex]) {
    let vbo = buffer::Buffer::new(verts);
    let mut buf_info = buffer::Info::new();
    buf_info
        .add(vbo, gpu.color_attr_info.permutation())
        .unwrap();
    gpu.draw_batches.push(DrawBatch::Colored { buf_info });
}

// --- Plugin ---

pub struct Render3dsPlugin;

impl Plugin for Render3dsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_gpu_resources);
        app.add_systems(PostUpdate, prepare_sprite_batches);
    }
}
