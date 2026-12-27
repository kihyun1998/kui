pub const REST_UNIT: f32 = 0.002;
pub const REST_PIXELS: f32 = 0.05;

#[derive(Clone, Copy, Debug, Default)]
pub struct Spring {
    pub value: f32,
    pub target: f32,
    velocity: f32,
}

impl Spring {
    const STIFFNESS: f32 = 420.0;
    const DAMPING: f32 = 28.0;

    pub fn new(value: f32, target: f32) -> Self {
        Self { value, target, velocity: 0.0 }
    }

    pub fn step(&mut self, dt: f32, rest: f32) -> bool {
        if !self.is_moving() {
            return false;
        }
        if dt.is_infinite() {
            *self = Self::new(self.target, self.target);
            return false;
        }
        const STEPS: u8 = 4;
        let h = dt / f32::from(STEPS);
        for _ in 0..STEPS {
            let force = Self::STIFFNESS * (self.target - self.value) - Self::DAMPING * self.velocity;
            self.velocity += force * h;
            self.value += self.velocity * h;
        }
        if (self.target - self.value).abs() < rest && self.velocity.abs() < 10.0 * rest {
            self.value = self.target;
            self.velocity = 0.0;
        }
        self.is_moving()
    }

    pub fn is_moving(&self) -> bool {
        self.value != self.target || self.velocity != 0.0
    }
}

pub fn step_all<'a>(springs: impl IntoIterator<Item = &'a mut Spring>, dt: f32, rest: f32) -> bool {
    springs.into_iter().fold(false, |moving, s| moving | s.step(dt, rest))
}

#[derive(Clone, Copy, Debug)]
pub struct Glide<const N: usize> {
    at: Option<[f32; N]>,
    lag: [Spring; N],
}

impl<const N: usize> Default for Glide<N> {
    fn default() -> Self {
        Self { at: None, lag: [Spring::default(); N] }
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

    pub fn drawn(&self) -> [f32; N] {
        let at = self.at.unwrap_or([0.0; N]);
        std::array::from_fn(|i| at[i] + self.lag[i].value)
    }

    pub fn step(&mut self, dt: f32, rest: f32) -> bool {
        step_all(self.lag.iter_mut(), dt, rest)
    }

    pub fn is_moving(&self) -> bool {
        self.lag.iter().any(Spring::is_moving)
    }
}
