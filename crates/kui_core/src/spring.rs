pub const REST_UNIT: f32 = 0.002;
pub const REST_PIXELS: f32 = 0.05;

/// How fast a spring goes. All are critically damped, so none swings past its target.
#[derive(Clone, Copy, Debug)]
pub enum Pace {
    Press,
    Move,
    Opening,
}

impl Pace {
    fn stiffness(self) -> f32 {
        match self {
            Self::Press => 900.0,
            Self::Move => 700.0,
            Self::Opening => 340.0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Spring {
    pub value: f32,
    pub target: f32,
    velocity: f32,
}

impl Spring {
    pub fn new(value: f32, target: f32) -> Self {
        Self { value, target, velocity: 0.0 }
    }

    pub fn step(&mut self, dt: f32, pace: Pace, rest: f32) -> bool {
        if !self.is_moving() {
            return false;
        }
        if dt.is_infinite() {
            *self = Self::new(self.target, self.target);
            return false;
        }
        let frequency = pace.stiffness().sqrt();
        let (left, decay) = (self.value - self.target, (-frequency * dt).exp());
        let push = self.velocity + frequency * left;
        let left = (left + push * dt) * decay;
        self.velocity = push * decay - frequency * left;
        self.value = self.target + left;
        if left.abs() < rest && self.velocity.abs() < 10.0 * rest {
            self.value = self.target;
            self.velocity = 0.0;
        }
        self.is_moving()
    }

    /// Goes where a hand puts it and takes on the speed of the hand. Reports whether that still changes.
    fn follow(&mut self, value: f32, dt: f32, rest: f32) -> bool {
        const MEMORY: f32 = 0.025;
        const SHORTEST: f32 = 0.004;
        let moved = value != self.value;
        let share = 1.0 - (-dt / MEMORY).exp();
        self.velocity += share * ((value - self.value) / dt.max(SHORTEST) - self.velocity);
        if !moved && self.velocity.abs() < 10.0 * rest {
            self.velocity = 0.0;
        }
        self.value = value;
        moved || self.velocity != 0.0
    }

    pub fn is_moving(&self) -> bool {
        self.value != self.target || self.velocity != 0.0
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Glide<const N: usize> {
    /// Whether a hand holds it, so that it does not move by itself.
    held: bool,
    at: Option<[f32; N]>,
    lag: [Spring; N],
}

impl<const N: usize> Default for Glide<N> {
    fn default() -> Self {
        Self { held: false, at: None, lag: [Spring::default(); N] }
    }
}

impl<const N: usize> Glide<N> {
    pub fn to(&mut self, at: [f32; N], smooth: bool) {
        if let (Some(old), true) = (self.at, smooth) {
            for (i, lag) in self.lag.iter_mut().enumerate() {
                lag.value += old[i] - at[i];
            }
        }
        self.at = Some(at);
    }

    /// Like [`to`](Self::to) for a part of something of which `seen` can be seen, from 0 to 1. While that is next to nothing it is there at once.
    pub fn go_while_seen(&mut self, at: [f32; N], seen: f32, smooth: bool) {
        const HIDDEN: f32 = 0.05;
        if seen < HIDDEN { self.jump(at) } else { self.to(at, smooth) }
    }

    pub fn target(&self) -> Option<[f32; N]> {
        self.at
    }

    /// Is at `at` at once, with nothing left of an earlier movement.
    pub fn jump(&mut self, at: [f32; N]) {
        *self = Self { at: Some(at), ..Self::default() };
    }

    pub fn drawn(&self) -> [f32; N] {
        let at = self.at.unwrap_or([0.0; N]);
        std::array::from_fn(|i| at[i] + self.lag[i].value)
    }

    pub fn hold(&mut self, value: [f32; N], dt: f32, rest: f32) -> bool {
        let at = self.at.unwrap_or(value);
        if !self.held {
            self.held = true;
            self.lag = std::array::from_fn(|i| Spring::new(value[i] - at[i], 0.0));
            return true;
        }
        self.lag.iter_mut().enumerate().fold(false, |moving, (i, s)| moving | s.follow(value[i] - at[i], dt, rest))
    }

    /// Lets it move again, from where it is and at the speed it has, which it returns.
    pub fn let_go(&mut self) -> [f32; N] {
        self.held = false;
        std::array::from_fn(|i| self.lag[i].velocity)
    }

    pub fn step(&mut self, dt: f32, rest: f32) -> bool {
        if self.held {
            return false;
        }
        self.lag.iter_mut().fold(false, |moving, s| moving | s.step(dt, Pace::Move, rest))
    }

    pub fn is_moving(&self) -> bool {
        self.lag.iter().any(Spring::is_moving)
    }
}
