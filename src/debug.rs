use glam::DVec3;

use crate::render::Camera;

bitflags::bitflags! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct DebugFlags: u8 {
        const STATS      = 1 << 0; // Position, velocity
        const CREATURES  = 1 << 1; // Skeleton, hitbox, view direction, path
        const PATH_NODES = 1 << 2; // Walkable points
        const PATH_GRID  = 1 << 3; // Grid between points
        const BVH        = 1 << 4; // Boxes around static objects
    }
}

const NEAR: f64 = 0.01;

pub struct DebugDraw {
    pub debug_flags: DebugFlags,
    lines: Vec<(DVec3, DVec3, u32)>,
    points: Vec<(DVec3, u32)>,
}

impl DebugDraw {
    pub fn new() -> Self {
        DebugDraw { debug_flags: DebugFlags::empty(), lines: Vec::new(), points: Vec::new() }
    }

    pub fn enabled(&self) -> bool {
        !self.debug_flags.is_empty()
    }

    pub fn line(&mut self, a: DVec3, b: DVec3, colour: u32) {
        if self.enabled() {
            self.lines.push((a, b, colour));
        }
    }

    pub fn point(&mut self, p: DVec3, colour: u32) {
        if self.enabled() {
            self.points.push((p, colour));
        }
    }

    pub fn capsule(&mut self, bottom: DVec3, radius: f64, height: f64, colour: u32) {
        if !self.enabled() {
            return;
        }
        let low = bottom + DVec3::Y * radius;
        let high = bottom + DVec3::Y * (height - radius);

        self.circle(low, radius, colour);
        self.circle(high, radius, colour);
        for dir in [DVec3::X, -DVec3::X, DVec3::Z, -DVec3::Z] {
            self.line(low + dir * radius, high + dir * radius, colour);
        }

        // Half circles over the top and under the bottom, in two planes
        for axis in [DVec3::X, DVec3::Z] {
            self.arc(high, axis, DVec3::Y, radius, colour);
            self.arc(low, axis, -DVec3::Y, radius, colour);
        }
    }

    fn arc(&mut self, centre: DVec3, side: DVec3, up: DVec3, radius: f64, colour: u32) {
        const SEGMENTS: usize = 8;
        let at = |i: usize| {
            let angle = i as f64 / SEGMENTS as f64 * std::f64::consts::PI;
            centre + (side * angle.cos() + up * angle.sin()) * radius
        };
        for i in 0..SEGMENTS {
            self.line(at(i), at(i + 1), colour);
        }
    }

    pub fn circle(&mut self, centre: DVec3, radius: f64, colour: u32) {
        const SEGMENTS: usize = 16;
        let at = |i: usize| {
            let angle = i as f64 / SEGMENTS as f64 * std::f64::consts::TAU;
            centre + DVec3::new(angle.cos(), 0.0, angle.sin()) * radius
        };
        for i in 0..SEGMENTS {
            self.line(at(i), at(i + 1), colour);
        }
    }

    pub fn draw(&mut self, buffer: &mut [u32], width: usize, height: usize, camera: &Camera) {
        if self.enabled() {
            let projector = Projector::new(camera, width, height);

            for &(a, b, colour) in &self.lines {
                if let Some((pa, pb)) = projector.project_line(a, b) {
                    draw_line(buffer, width, height, pa, pb, colour);
                }
            }

            for &(p, colour) in &self.points {
                if let Some((x, y)) = projector.project(p) {
                    draw_dot(buffer, width, height, x, y, colour);
                }
            }
        }

        self.lines.clear();
        self.points.clear();
    }
}

struct Projector {
    world_to_cam: glam::DMat4,
    cam_pos: DVec3,
    half_w: f64,
    half_h: f64,
    width: f64,
    height: f64,
}

impl Projector {
    fn new(camera: &Camera, width: usize, height: usize) -> Self {
        Projector {
            world_to_cam: camera.cam_to_world.inverse(),
            cam_pos: camera.pos,
            half_w: camera.half_w,
            half_h: camera.half_h,
            width: width as f64,
            height: height as f64,
        }
    }

    fn to_camera(&self, p: DVec3) -> DVec3 {
        self.world_to_cam.transform_vector3(p - self.cam_pos)
    }

    fn to_screen(&self, d: DVec3) -> (f64, f64) {
        let u = d.x / -d.z;
        let v = d.y / -d.z;
        let x = (u / self.half_w + 1.0) * 0.5 * self.width - 0.5;
        let y = (1.0 - v / self.half_h) * 0.5 * self.height - 0.5;
        (x, y)
    }

    fn project(&self, p: DVec3) -> Option<(f64, f64)> {
        let d = self.to_camera(p);
        (d.z <= -NEAR).then(|| self.to_screen(d))
    }

    fn project_line(&self, a: DVec3, b: DVec3) -> Option<((f64, f64), (f64, f64))> {
        let mut a = self.to_camera(a);
        let mut b = self.to_camera(b);

        let a_in = a.z <= -NEAR;
        let b_in = b.z <= -NEAR;
        if !a_in && !b_in {
            return None;
        }
        if !a_in || !b_in {
            let t = (-NEAR - a.z) / (b.z - a.z);
            let hit = a + (b - a) * t;
            if a_in { b = hit } else { a = hit }
        }

        Some((self.to_screen(a), self.to_screen(b)))
    }
}

fn draw_dot(buffer: &mut [u32], width: usize, height: usize, x: f64, y: f64, colour: u32) {
    let cx = x.round() as i64;
    let cy = y.round() as i64;
    for py in cy - 1..=cy + 1 {
        for px in cx - 1..=cx + 1 {
            if px >= 0 && py >= 0 && (px as usize) < width && (py as usize) < height {
                buffer[py as usize * width + px as usize] = colour;
            }
        }
    }
}

fn clip(a: (f64, f64), b: (f64, f64), width: f64, height: f64) -> Option<((f64, f64), (f64, f64))> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let mut t0: f64 = 0.0;
    let mut t1: f64 = 1.0;

    for (p, q) in [
        (-dx, a.0),                 // Left
        (dx, width - 1.0 - a.0),    // Right
        (-dy, a.1),                 // Top
        (dy, height - 1.0 - a.1),   // Bottom
    ] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else {
            let t = q / p;
            if p < 0.0 {
                t0 = t0.max(t);
            } else {
                t1 = t1.min(t);
            }
        }
    }

    if t0 > t1 {
        return None;
    }
    Some((
        (a.0 + dx * t0, a.1 + dy * t0),
        (a.0 + dx * t1, a.1 + dy * t1),
    ))
}

fn draw_line(buffer: &mut [u32], width: usize, height: usize, a: (f64, f64), b: (f64, f64), colour: u32) {
    let Some((a, b)) = clip(a, b, width as f64, height as f64) else {
        return;
    };

    let (mut x0, mut y0) = (a.0.round() as i64, a.1.round() as i64);
    let (x1, y1) = (b.0.round() as i64, b.1.round() as i64);

    let dx = (x1 - x0).abs();
    let dy = -(y1 - y0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;

    loop {
        if x0 >= 0 && y0 >= 0 && (x0 as usize) < width && (y0 as usize) < height {
            buffer[y0 as usize * width + x0 as usize] = colour;
        }
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x0 += sx;
        }
        if e2 <= dx {
            err += dx;
            y0 += sy;
        }
    }
}
