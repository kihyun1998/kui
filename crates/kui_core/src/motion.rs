use std::rc::Rc;

use crate::{
    scene::{Color, Rect},
    spring::{Glide, Pace, REST_PIXELS, REST_UNIT, Spring},
    theme::Theme,
    view::Motion,
};

const SAME_PLACE: f32 = 0.01;

/// How far something is that starts at `from` of a way and ends at `to`, slow at both ends.
pub(crate) fn eased(from: f32, to: f32, at: f32) -> f32 {
    let t = ((at - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A colour that moves without passing through black when one end is transparent.
#[derive(Default)]
pub(crate) struct Shade {
    premultiplied: Glide<4>,
}

impl Shade {
    fn new(color: Color) -> Self {
        let mut shade = Self::default();
        shade.to(color, false);
        shade
    }

    pub fn to(&mut self, color: Color, smooth: bool) {
        let [r, g, b, a] = color.0;
        self.premultiplied.to([r * a, g * a, b * a, a], smooth);
    }

    pub fn drawn(&self) -> Color {
        let [r, g, b, a] = self.premultiplied.drawn();
        if a <= 0.0 { Color::TRANSPARENT } else { Color([r / a, g / a, b / a, a].map(|v| v.clamp(0.0, 1.0))) }
    }

    fn step(&mut self, dt: f32) -> bool {
        self.premultiplied.step(dt, REST_UNIT)
    }
}

/// The theme a control is drawn in, whose colours can be on their way to those of another one.
#[derive(Default)]
pub(crate) struct Palette {
    theme: Option<Rc<Theme>>,
    moving: Option<Box<[Shade; Theme::COLORS]>>,
}

impl Palette {
    pub fn to(&mut self, theme: &Rc<Theme>, smooth: bool) {
        let old = self.theme.replace(theme.clone());
        let Some(old) = old.filter(|old| !Rc::ptr_eq(old, theme) && old != theme) else { return };
        let moving = self.moving.get_or_insert_with(|| Box::new(old.colors().map(Shade::new)));
        moving.iter_mut().zip(theme.colors()).for_each(|(shade, color)| shade.to(color, smooth));
    }

    /// `theme`, with the colours it is drawn in now.
    pub fn drawn(&self, theme: &Rc<Theme>) -> Rc<Theme> {
        let Some(moving) = &self.moving else { return theme.clone() };
        let mut drawn = Theme::clone(theme);
        drawn.colors_mut().into_iter().zip(moving.iter()).for_each(|(color, shade)| *color = shade.drawn());
        Rc::new(drawn)
    }

    fn step(&mut self, dt: f32) -> bool {
        let moves = self.moving.iter_mut().flat_map(|m| m.iter_mut()).fold(false, |moving, s| moving | s.step(dt));
        if !moves {
            self.moving = None;
        }
        moves
    }
}

#[derive(Default)]
pub(crate) struct Animation {
    pub hover: Spring,
    pub press: Spring,
    pub size: Glide<2>,
    pub opacity: Glide<1>,
    /// Whether a toggle is on, or an input or something in a menu has the keyboard, from 0 to 1.
    pub on: Glide<1>,
    pub off: Glide<1>,
    /// Where the marker of a tab list starts and how wide it is, or the top and the height of the highlight of a menu.
    pub marker: Glide<2>,
    /// The background of a container, or the colour of text.
    pub fill: Shade,
    pub outline: Shade,
    pub palette: Palette,
    presence: Spring,
    lag: [Spring; 2],
    in_surface: [f32; 2],
    in_container: Option<[f32; 2]>,
}

impl Animation {
    pub fn new(appears: bool) -> Self {
        Self { presence: Spring::new(if appears { 0.0 } else { 1.0 }, 1.0), ..Self::default() }
    }

    pub fn leave(&mut self) {
        self.presence.target = 0.0;
    }

    pub fn come_back(&mut self) {
        self.presence.target = 1.0;
    }

    pub fn skip_way_in(&mut self) {
        self.presence.value = 1.0;
    }

    /// How much of its way in it has gone, from 0 to 1.
    pub fn presence(&self) -> f32 {
        self.presence.value.clamp(0.0, 1.0)
    }

    pub fn has_left(&self) -> bool {
        self.presence.target == 0.0 && self.presence.value <= 0.0
    }

    pub fn move_to(&mut self, spot: &mut Spot, travel: Travel) {
        for d in 0..2 {
            let by = match (travel, self.in_container) {
                (Travel::Stay, _) => -spot.moved_back[d],
                (Travel::Smooth, Some(in_container)) if (in_container[d] - spot.in_container[d]).abs() > SAME_PLACE => {
                    self.in_surface[d] - spot.in_surface[d] - spot.moved_back[d]
                }
                _ => 0.0,
            };
            self.lag[d].value += by;
            spot.moved_back[d] += by;
        }
        self.in_container = Some(spot.in_container);
        self.in_surface = spot.in_surface;
    }

    pub fn step(&mut self, dt: f32) -> bool {
        self.lag.iter_mut().fold(false, |moving, s| moving | s.step(dt, Pace::Move, REST_PIXELS))
            | self.hover.step(dt, Pace::Move, REST_UNIT)
            | self.press.step(dt, Pace::Press, REST_UNIT)
            | self.presence.step(dt, Pace::Opening, REST_UNIT)
            | self.size.step(dt, REST_PIXELS)
            | self.opacity.step(dt, REST_UNIT)
            | self.on.step(dt, REST_UNIT)
            | self.off.step(dt, REST_UNIT)
            | self.marker.step(dt, REST_PIXELS)
            | self.fill.step(dt)
            | self.outline.step(dt)
            | self.palette.step(dt)
    }

    pub fn drawn_rect(&self, rect: Rect, shift: [f32; 2]) -> Rect {
        let [w, h] = self.size.drawn().map(|v| v.max(0.0));
        Rect { x: rect.x + shift[0], y: rect.y + shift[1], w, h }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Travel {
    Jump,
    Smooth,
    Stay,
}

#[derive(Clone, Default)]
pub(crate) struct Spot {
    pub at: [f32; 2],
    in_container: [f32; 2],
    in_surface: [f32; 2],
    moved_back: [f32; 2],
    pub animate: bool,
    /// Whether its colours move although it is not animated itself, since it is a part of a control that is.
    pub recolors: bool,
    pub leaving: bool,
    pub theme: Rc<Theme>,
}

pub(crate) struct Inside {
    at: [f32; 2],
    scrolled: f64,
    in_surface: [f32; 2],
    pub spot: Spot,
}

impl Inside {
    pub fn new(spot: Spot) -> Self {
        Self { at: spot.at, scrolled: 0.0, in_surface: spot.in_surface, spot }
    }

    pub fn new_surface(at: [f32; 2], scrolled: f64, spot: Spot) -> Self {
        Self { at, scrolled, in_surface: [0.0; 2], spot: Spot { moved_back: [0.0; 2], ..spot } }
    }

    pub fn to(&self, x: f32, y: f64) -> Spot {
        Spot {
            at: [self.at[0] + x, self.at[1] + (y - self.scrolled) as f32],
            in_container: [x, y as f32],
            in_surface: [self.in_surface[0] + x, self.in_surface[1] + y as f32],
            animate: false,
            recolors: false,
            ..self.spot.clone()
        }
    }

    pub fn to_leaver(&self, animation: &Animation) -> Spot {
        let [x, y] = animation.in_surface;
        Spot { leaving: true, ..self.to(x - self.in_surface[0], f64::from(y - self.in_surface[1])) }
    }
}

/// A surface on its way from one box to another.
#[derive(Clone, Copy)]
pub(crate) struct Grown {
    pub body: Rect,
    /// How much of what is inside it can be seen, and how far that is from its place.
    pub inside: f32,
    pub shift: [f32; 2],
}

#[derive(Clone)]
pub(crate) struct Around {
    pub theme: Rc<Theme>,
    /// The colour behind what is drawn.
    pub ground: Color,
    pub opacity: f32,
    pub shift: [f32; 2],
    pub slide: [f32; 2],
    pub greyed: Option<(Color, f32)>,
    /// For the surface that comes next.
    pub grown: Option<Grown>,
}

impl Around {
    pub fn ink(&self, ink: Color) -> Color {
        self.greyed.map_or(ink, |(grey, share)| ink.mix(grey.alpha(grey.0[3] * ink.0[3]), share))
    }

    pub fn and(&self, animation: &Animation, appear: Option<Motion>) -> Self {
        let mut around = self.clone();
        around.opacity *= animation.opacity.drawn()[0].clamp(0.0, 1.0) * animation.presence.value.clamp(0.0, 1.0);
        let from = appear.map_or([0.0; 2], |motion| motion.from);
        for (d, from) in from.into_iter().enumerate() {
            let slide = from * (1.0 - animation.presence.value);
            around.slide[d] += slide;
            around.shift[d] += slide + animation.lag[d].value;
        }
        around
    }
}
