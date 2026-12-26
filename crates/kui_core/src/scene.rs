#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }

    pub fn inset(&self, dx: f32, dy: f32) -> Self {
        Self { x: self.x + dx, y: self.y + dy, w: self.w - 2.0 * dx, h: self.h - 2.0 * dy }
    }
}

/// An sRGB colour with straight alpha, each channel in `0.0..=1.0`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color(pub [f32; 4]);

impl Color {
    pub const WHITE: Self = Self([1.0; 4]);
    pub const TRANSPARENT: Self = Self([0.0; 4]);

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self([r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0])
    }

    pub const fn alpha(self, a: f32) -> Self {
        Self([self.0[0], self.0[1], self.0[2], a])
    }

    pub fn mix(self, other: Self, t: f32) -> Self {
        Self(std::array::from_fn(|i| self.0[i] + (other.0[i] - self.0[i]) * t))
    }
}

/// One instanced quad, laid out as the vertex attributes every [`Backend`] reads.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Quad {
    pub rect: [f32; 4],
    /// Corner radius, shadow softness, 1.0 for a glyph, unused.
    pub params: [f32; 4],
    pub color: [f32; 4],
    pub uv: [f32; 4],
}

/// The rows of the glyph atlas that changed since the last frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DirtyRows {
    pub start: usize,
    pub end: usize,
}

pub struct Frame<'a> {
    pub quads: &'a [Quad],
    pub background: Color,
    /// Coverage bytes of a square texture, [`ATLAS_SIZE`] on each side.
    pub atlas: &'a [u8],
    pub atlas_dirty: Option<DirtyRows>,
}

pub const ATLAS_SIZE: usize = 2048;

/// The only thing kui asks of a GPU API.
pub trait Backend {
    /// `width` and `height` are in physical pixels, `scale` is physical pixels per logical pixel.
    fn resize(&mut self, width: u32, height: u32, scale: f32);
    /// Returns `false` when nothing reached the screen and the frame must be drawn again.
    fn draw(&mut self, frame: &Frame) -> bool;
}

#[derive(Default)]
pub(crate) struct Scene {
    pub quads: Vec<Quad>,
    /// Cuts glyphs and square-cornered rectangles at its left and right edges.
    pub clip: Option<Rect>,
}

impl Scene {
    pub fn rect(&mut self, r: Rect, radius: f32, color: Color) {
        self.push(r, [radius, 0.0, 0.0, 0.0], color, [0.0; 4]);
    }

    pub fn shadow(&mut self, r: Rect, radius: f32, softness: f32, color: Color) {
        self.push(r, [radius, softness, 0.0, 0.0], color, [0.0; 4]);
    }

    pub fn glyph(&mut self, r: Rect, uv: [f32; 4], color: Color) {
        self.push(r, [0.0, 0.0, 1.0, 0.0], color, uv);
    }

    fn push(&mut self, mut r: Rect, params: [f32; 4], color: Color, mut uv: [f32; 4]) {
        if let Some(clip) = self.clip {
            let (left, right) = (r.x.max(clip.x), (r.x + r.w).min(clip.x + clip.w));
            if right <= left {
                return;
            }
            uv[0] += uv[2] * (left - r.x) / r.w;
            uv[2] *= (right - left) / r.w;
            (r.x, r.w) = (left, right - left);
        }
        self.quads.push(Quad { rect: [r.x, r.y, r.w, r.h], params, color: color.0, uv });
    }
}
