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

    pub fn albedo(&self, uv: DVec2, normal: DVec3) -> DVec3 {
        match &self.texture {
            Some(tex) => self.colour * tex.sample(uv, normal),
            None => self.colour,
        }
    }
}

impl Texture {
    pub fn sample(&self, uv: DVec2, normal: DVec3) -> DVec3 {
        match self {
            Texture::Checker { a, b, count } => {
                let n = *count as f64;
                let cell = ((uv + 1.0) * 0.5 * n)
                    .floor()
                    .clamp(DVec2::ZERO, DVec2::splat(n - 1.0));
                let even = (cell.x as u32 + cell.y as u32).is_multiple_of(2);
                if even { *a } else { *b }
            }
        }
    }
}
