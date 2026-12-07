use glam::DVec3;

pub const AMBIENT: f64 = 0.1;

pub struct Light {
    pub position: DVec3,
    pub intensity: f64,
    pub colour: DVec3,
}

pub struct DirectionalLight {
    pub direction: DVec3,
    pub intensity: f64,
    pub colour: DVec3,
}
