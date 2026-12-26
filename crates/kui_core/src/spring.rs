#[derive(Clone, Copy, Debug, Default)]
pub struct Spring {
    pub value: f32,
    pub target: f32,
    velocity: f32,
}

impl Spring {
    const STIFFNESS: f32 = 420.0;
    const DAMPING: f32 = 28.0;

    /// Advances by `dt` seconds and reports whether the spring is still moving.
    pub fn step(&mut self, dt: f32) -> bool {
        const STEPS: u8 = 4;
        let h = dt / f32::from(STEPS);
        for _ in 0..STEPS {
            let force = Self::STIFFNESS * (self.target - self.value) - Self::DAMPING * self.velocity;
            self.velocity += force * h;
            self.value += self.velocity * h;
        }
        if (self.target - self.value).abs() < 0.002 && self.velocity.abs() < 0.02 {
            self.value = self.target;
            self.velocity = 0.0;
        }
        self.is_moving()
    }

    pub fn is_moving(&self) -> bool {
        self.value != self.target || self.velocity != 0.0
    }
}
