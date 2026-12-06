use glam::{DVec2, DVec3};

#[derive(Debug, Clone)]
pub struct Material {
    pub colour: DVec3,
    pub texture: Option<Texture>,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub enum Texture {
    Checker { a: DVec3, b: DVec3, count: u32 },
    SolidChecker { a: DVec3, b: DVec3, scale: f64 },
}

#[allow(dead_code)]
impl Material {
    pub fn solid(colour: DVec3) -> Self {
        Material { colour, texture: None }
    }

    pub fn checker(a: DVec3, b: DVec3, count: u32) -> Self {
        assert!(count > 0, "checker count must be at least 1");
        Material {
            colour: DVec3::ONE,
            texture: Some(Texture::Checker { a, b, count }),
        }
    }

    pub fn solid_checker(a: DVec3, b: DVec3, scale: f64) -> Self {
        assert!(scale > 0.0, "checker scale must be positive");
        Material {
            colour: DVec3::ONE,
            texture: Some(Texture::SolidChecker { a, b, scale }),
        }
    }

    pub fn albedo(&self, uv: DVec2, p: DVec3, normal: DVec3) -> DVec3 {
        match &self.texture {
            Some(tex) => self.colour * tex.sample(uv, p, normal),
            None => self.colour,
        }
    }
}

impl Texture {
    pub fn sample(&self, uv: DVec2, p: DVec3, normal: DVec3) -> DVec3 {
        match self {
            Texture::Checker { a, b, count } => {
                let n = *count as f64;
                let cell = ((uv + 1.0) * 0.5 * n)
                    .floor()
                    .clamp(DVec2::ZERO, DVec2::splat(n - 1.0));
                let even = (cell.x as u32 + cell.y as u32) % 2 == 0;
                if even { *a } else { *b }
            }
            Texture::SolidChecker { a, b, scale } => {
                let q = p - normal * (1e-6 * scale);
                let cell = (q / *scale).floor();
                let sum = cell.x as i64 + cell.y as i64 + cell.z as i64;
                if sum.rem_euclid(2) == 0 { *a } else { *b }
            }
        }
    }
}