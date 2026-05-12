use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::*;
use citro2d::color::Rgba;
use citro2d::draw::Ctx;
use citro2d::image::Image;

// --- Components ---

/// Handle to a loaded texture.
#[derive(Component, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct TextureHandle(pub usize);

/// A textured sprite. Requires TextureHandle + Transform.
#[derive(Component, Debug, Copy, Clone)]
pub struct Sprite {
    // Sub image
}

impl Default for Sprite {
    fn default() -> Self {
        Self {}
    }
}

/// A colored rectangle (no texture). Requires Transform.
#[derive(Component, Debug, Copy, Clone)]
pub struct ColorRect {
    pub width: f32,
    pub height: f32,
    pub color: Rgba,
}

// --- Texture storage ---

pub struct TextureStorage {
    textures: Vec<Image>,
}

impl TextureStorage {
    pub fn new() -> Self {
        Self {
            textures: Vec::new(),
        }
    }

    /// Load a .png texture file from the given path. Returns a handle.
    pub fn load_png(&mut self, path: &str) -> TextureHandle {
        let image = image::open(path).unwrap_or_else(|e| panic!("failed to read {path}: {e}"));
        let tex = Image::from_image(image);
        self.textures.push(tex);
        TextureHandle(self.textures.len() - 1)
    }

    pub fn get(&self, handle: &TextureHandle) -> Option<&Image> {
        self.textures.get(handle.0)
    }

    pub fn get_mut(&mut self, handle: &TextureHandle) -> Option<&mut Image> {
        self.textures.get_mut(handle.0)
    }
}

// --- Batch preparation system ---

pub enum Drawable {
    Textured {
        sprite: Sprite,
        tex: TextureHandle,
        transform: Transform,
    },
    Colored {
        rect: ColorRect,
        transform: Transform,
    },
}
impl Drawable {
    pub fn z(&self) -> f32 {
        match self {
            Drawable::Textured { transform, .. } => transform.translation.z,
            Drawable::Colored { transform, .. } => transform.translation.z,
        }
    }
}

pub struct BevyWorld<'app> {
    pub world: &'app mut World,
}
impl citro2d::draw::Drawable for BevyWorld<'_> {
    fn draw(self, ctx: &mut Ctx) -> citro2d::draw::Result {
        self.world.run_system_once_with(render, ctx).unwrap()
    }
}
fn render(
    mut ctx: InMut<Ctx>,
    mut tex_storage: NonSendMut<TextureStorage>,
    textured_query: Query<(&Sprite, &TextureHandle, &Transform)>,
    colored_query: Query<(&ColorRect, &Transform)>,
) -> citro2d::draw::Result {
    let mut to_draw = Vec::new();

    for (sprite, tex, transform) in textured_query.iter() {
        to_draw.push(Drawable::Textured {
            sprite: *sprite,
            tex: *tex,
            transform: *transform,
        });
    }

    for (rect, transform) in colored_query.iter() {
        to_draw.push(Drawable::Colored {
            rect: *rect,
            transform: *transform,
        });
    }

    // Sort by z (most negative = drawn first = furthest back)
    // TODO: is this required?
    to_draw.sort_by(|a, b| a.z().partial_cmp(&b.z()).unwrap());

    for drawable in to_draw {
        match drawable {
            Drawable::Textured {
                sprite,
                tex,
                transform,
            } => {
                // TODO: apply transform.scale

                let texture = tex_storage.get_mut(&tex).unwrap();
                ctx.image(texture, transform.translation.x, transform.translation.y)?;
            }
            Drawable::Colored { rect, transform } => {
                // TODO: apply transform.scale

                ctx.draw(citro2d::draw::Rectangle {
                    x: transform.translation.x,
                    y: transform.translation.y,
                    w: rect.width,
                    h: rect.height,
                    d: transform.translation.z,
                    c_tl: rect.color,
                    c_tr: rect.color,
                    c_bl: rect.color,
                    c_br: rect.color,
                })?;
            }
        }
    }

    Ok(())
}
