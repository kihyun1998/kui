use std::rc::Rc;

use crate::{
    scene::{Color, Rect},
    spring::{Glide, REST_PIXELS, REST_UNIT, Spring, step_all},
    theme::Theme,
    view::Motion,
};

const SAME_PLACE: f32 = 0.01;

#[derive(Default)]
pub(crate) struct Animation {
    pub hover: Spring,
    pub press: Spring,
    pub size: Glide<2>,
    pub opacity: Glide<1>,
    premultiplied_fill: Glide<4>,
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

    pub fn fill_with(&mut self, color: Color, smooth: bool) {
        let [r, g, b, a] = color.0;
        self.premultiplied_fill.to([r * a, g * a, b * a, a], smooth);
    }

    pub fn step(&mut self, dt: f32) -> bool {
        step_all([&mut self.hover, &mut self.press, &mut self.presence], dt, REST_UNIT)
            | step_all(&mut self.lag, dt, REST_PIXELS)
            | self.size.step(dt, REST_PIXELS)
            | self.opacity.step(dt, REST_UNIT)
            | self.premultiplied_fill.step(dt, REST_UNIT)
    }

    pub fn drawn_rect(&self, rect: Rect, shift: [f32; 2]) -> Rect {
        let [w, h] = self.size.drawn().map(|v| v.max(0.0));
        Rect { x: rect.x + shift[0], y: rect.y + shift[1], w, h }
    }

    pub fn drawn_fill(&self) -> Color {
        let [r, g, b, a] = self.premultiplied_fill.drawn();
        if a <= 0.0 { Color::TRANSPARENT } else { Color([r / a, g / a, b / a, a].map(|v| v.clamp(0.0, 1.0))) }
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
            ..self.spot.clone()
        }
    }

    pub fn to_leaver(&self, animation: &Animation) -> Spot {
        let [x, y] = animation.in_surface;
        Spot { leaving: true, ..self.to(x - self.in_surface[0], f64::from(y - self.in_surface[1])) }
    }
}

#[derive(Clone)]
pub(crate) struct Around {
    pub theme: Rc<Theme>,
    pub opacity: f32,
    pub shift: [f32; 2],
    pub slide: [f32; 2],
}

impl Around {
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
