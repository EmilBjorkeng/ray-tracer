pub struct FpsCounter {
    frames: u32,
    elapsed: f64,
    pub fps: f64,
}

impl FpsCounter {
    pub fn new() -> Self {
        Self { frames: 0, elapsed: 0.0, fps: 0.0 }
    }

    pub fn update(&mut self, dt: f64) -> Option<f64> {
        self.frames += 1;
        self.elapsed += dt;
        if self.elapsed >= 1.0 {
            self.fps = self.frames as f64 / self.elapsed;
            self.frames = 0;
            self.elapsed = 0.0;
            return Some(self.fps);
        }
        None
    }
}
