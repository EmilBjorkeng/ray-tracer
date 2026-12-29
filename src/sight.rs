use glam::DVec3;

use crate::scene::{Scene, View};
use crate::object::Object;

// Closer than this targets become easier to see
const NEAR_DISTANCE: f64 = 8.0;

#[derive(Clone, Copy)]
pub struct Eyesight {
    pub dark: f64,       // Sees nothing at or below this light
    pub bright: f64,     // Sees perfectly at or above this light
    pub threshold: f64,  // How much must be visible to count as seen
    pub near_boost: f64, // Max light boost up close
}

#[allow(dead_code)]
impl Eyesight {
    pub const PLAYER: Self = Eyesight { dark: 0.003, bright: 0.09, threshold: 0.1, near_boost: 2.0 };

    pub const NIGHT_VISION: Self = Eyesight { dark: 0.0005, bright: 0.015, threshold: 0.2, near_boost: 4.0 };
    pub const ALMOST_PLAYER: Self = Eyesight { dark: 0.006, bright: 0.18, threshold: 0.2, near_boost: 4.0 };
    pub const NORMAL: Self = Eyesight { dark: 0.012, bright: 0.36, threshold: 0.2, near_boost: 4.0 };
    pub const BAD_NIGHT_VISION: Self = Eyesight { dark: 0.048, bright: 1.44, threshold: 0.2, near_boost: 4.0 };
}

#[derive(Clone, Copy)]
pub struct SightTarget {
    pub offset: DVec3,
    pub light: f64,
}

impl SightTarget {
    pub fn new(offset: DVec3) -> Self {
        SightTarget { offset, light: 0.0 }
    }

    pub fn position(&self, owner_position: DVec3) -> DVec3 {
        owner_position + self.offset
    }
}

pub fn light_targets(
    targets: &mut [SightTarget],
    owner_position: DVec3,
    scene: &Scene,
    skip: impl Fn(&Object) -> bool,
) {
    for target in targets {
        target.light = scene.light_at(target.position(owner_position), &skip);
    }
}

pub fn visibility(
    view: &View,
    eyes: &Eyesight,
    targets: &[SightTarget],
    owner_position: DVec3,
    scene: &Scene,
    skip: impl Fn(&Object) -> bool,
) -> f64 {
    if targets.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0;
    for target in targets {
        let position = target.position(owner_position);
        let distance = position.distance(view.eye).max(0.01);
        let boost = (NEAR_DISTANCE / distance).clamp(1.0, eyes.near_boost);

        let seen = perceived(eyes.dark, eyes.bright, target.light * boost);
        if seen > 0.0 && scene.is_visible(view, position, &skip) {
            sum += seen;
        }
    }
    sum / targets.len() as f64
}

fn perceived(dark: f64, bright: f64, light: f64) -> f64 {
    if light <= dark {
        return 0.0;
    }
    let t = ((light / dark).ln() / (bright / dark).ln()).min(1.0);
    t * t * (3.0 - 2.0 * t)
}