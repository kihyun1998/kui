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

    /// The box `t` of the way from this one to `other`.
    pub(crate) fn mix(self, other: Self, t: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        Self { x: mix(self.x, other.x), y: mix(self.y, other.y), w: mix(self.w, other.w), h: mix(self.h, other.h) }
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

    /// How it looks in front of `below`. One of them must be visible.
    pub(crate) fn over(self, below: Self) -> Self {
        let ([.., a], [.., b]) = (self.0, below.0);
        let alpha = a + b * (1.0 - a);
        below.mix(self, a / alpha).alpha(alpha)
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
    /// Corner radius, shadow softness, 1.0 for a glyph, corner radius of `clip`.
    pub params: [f32; 4],
    pub color: [f32; 4],
    pub uv: [f32; 4],
    /// Left, top, right and bottom of the area it may draw in.
    pub clip: [f32; 4],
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

/// The area that what is drawn is cut to.
#[derive(Clone, Copy)]
pub(crate) struct Clip {
    sides: [f32; 4],
    radius: f32,
}

pub(crate) struct Scene {
    pub quads: Vec<Quad>,
    pub clip: Clip,
    pub opacity: f32,
}

/// How far the mark of the keyboard reaches. Half of it is space.
const RING: f32 = 4.0;
/// How far outside its edge the shaders draw a shadow at half strength, as a share of its softness. CSS does so on the edge.
const SHADOW_MIDDLE: f32 = 0.25;
const NO_CLIP: Clip = Clip { sides: [-1e6, -1e6, 1e6, 1e6], radius: 0.0 };

impl Default for Scene {
    fn default() -> Self {
        Self { quads: Vec::new(), clip: NO_CLIP, opacity: 1.0 }
    }
}

impl Scene {
    pub fn clear(&mut self) {
        self.quads.clear();
        self.begin_layer(1.0);
    }

    pub fn begin_layer(&mut self, opacity: f32) {
        (self.clip, self.opacity) = (NO_CLIP, opacity);
    }

    /// Cuts what follows to `r` as well, and returns the clip to put back afterwards.
    pub fn narrow(&mut self, r: Rect) -> Clip {
        let old = self.clip;
        let [left, top, right, bottom] = old.sides;
        let sides = [left.max(r.x), top.max(r.y), right.min(r.x + r.w), bottom.min(r.y + r.h)];
        let nearest = (0..4).map(|i| (sides[i] - old.sides[i]).abs()).fold(f32::MAX, f32::min);
        self.clip = Clip { sides, radius: (old.radius - nearest).max(0.0) };
        old
    }

    /// Like [`narrow`](Self::narrow) for a box with round corners that nothing cuts yet.
    pub fn narrow_round(&mut self, r: Rect, radius: f32) -> Clip {
        let old = self.narrow(r);
        self.clip.radius = radius.min(r.w / 2.0).min(r.h / 2.0).max(0.0);
        old
    }

    /// Whether anything between `top` and `bottom` can be seen.
    pub fn shows(&self, top: f32, bottom: f32) -> bool {
        bottom > self.clip.sides[1] && top < self.clip.sides[3]
    }

    pub fn rect(&mut self, r: Rect, radius: f32, color: Color) {
        self.push(r, [radius, 0.0, 0.0], color, [0.0; 4]);
    }

    /// A box with a line inside its edge.
    pub fn outlined(&mut self, r: Rect, radius: f32, width: f32, line: Color, fill: Color) {
        self.rect(r, radius, line);
        self.rect(r.inset(width, width), (radius - width).max(0.0), fill);
    }

    /// Marks what has the keyboard with a line around `r`, a little away from it.
    pub fn ring(&mut self, r: Rect, radius: f32, color: Color, ground: Color) {
        self.outlined(r.inset(-RING, -RING), radius + RING, RING / 2.0, color, ground);
    }

    /// A soft shadow, as wide as CSS draws one with the same `blur`.
    pub fn shadow(&mut self, r: Rect, radius: f32, blur: f32, color: Color) {
        let softness = blur * 0.75;
        let inwards = softness * SHADOW_MIDDLE;
        self.push(r.inset(inwards, inwards), [(radius - inwards).max(0.0), softness, 0.0], color, [0.0; 4]);
    }

    pub fn glyph(&mut self, r: Rect, uv: [f32; 4], color: Color) {
        self.push(r, [0.0, 0.0, 1.0], color, uv);
    }

    fn push(&mut self, r: Rect, [radius, softness, glyph]: [f32; 3], color: Color, uv: [f32; 4]) {
        let Clip { sides, radius: cut } = self.clip;
        let (margin, [left, top, right, bottom]) = (softness * 1.5 + 1.0, sides);
        let outside = r.x - margin >= right || r.x + r.w + margin <= left || r.y - margin >= bottom || r.y + r.h + margin <= top;
        if outside || right <= left || bottom <= top {
            return;
        }
        let color = color.alpha(color.0[3] * self.opacity).0;
        self.quads.push(Quad { rect: [r.x, r.y, r.w, r.h], params: [radius, softness, glyph, cut], color, uv, clip: sides });
    }
}
