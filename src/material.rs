use glam::{DVec2, DVec3};
use std::fmt;
use std::path::Path;
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct Material {
    pub colour: DVec3,
    pub texture: Option<Texture>,
    pub specular: f64,
    pub metallic: f64,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub enum Texture {
    Checker { a: DVec3, b: DVec3, count: u32 },
    Imagetexture(ImageData),
}

#[allow(dead_code)]
impl Material {
    pub fn solid(colour: DVec3) -> Self {
        Material {colour, texture: None, specular: 0.0, metallic: 0.0}
    }

    pub fn checker(a: DVec3, b: DVec3, count: u32) -> Self {
        assert!(count > 0, "checker count must be at least 1");
        Material {
            texture: Some(Texture::Checker { a, b, count }),
            ..Self::solid(DVec3::ONE)
        }
    }

    pub fn image_texture(path: impl AsRef<Path>) -> image::ImageResult<Self> {
        Ok(Material {
            texture: Some(Texture::Imagetexture(ImageData::load(path.as_ref())?)),
            ..Self::solid(DVec3::ONE)
        })
    }

    pub fn with_metallic(mut self, metallic: f64) -> Self {
        self.metallic = metallic;
        self
    }

    pub fn with_specular(mut self, specular: f64) -> Self {
        self.specular = specular;
        self
    }

    pub fn albedo(&self, uv: DVec2) -> DVec3 {
        match &self.texture {
            Some(tex) => self.colour * tex.sample(uv),
            None => self.colour,
        }
    }
}

impl Texture {
    pub fn sample(&self, uv: DVec2) -> DVec3 {
        match self {
            Texture::Checker { a, b, count } => {
                let n = *count as f64;
                let cell = ((uv + 1.0) * 0.5 * n)
                    .floor()
                    .clamp(DVec2::ZERO, DVec2::splat(n - 1.0));
                let even = (cell.x as u32 + cell.y as u32).is_multiple_of(2);
                if even { *a } else { *b }
            }
            Texture::Imagetexture(img) => img.sample(uv),
        }
    }
}

pub fn srgb_to_linear(c: f64) -> f64 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

pub fn linear_to_srgb(c: f64) -> f64 {
    if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

pub fn hex(rgb: u32) -> DVec3 {
    let c = |shift: u32| srgb_to_linear(((rgb >> shift) & 0xFF) as f64 / 255.0);
    DVec3::new(c(16), c(8), c(0))
}

#[derive(Clone)]
pub struct ImageData {
    width: u32,
    height: u32,
    pixels: Arc<[DVec3]>,
}

impl fmt::Debug for ImageData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ImageData")
            .field("width", &self.width)
            .field("height", &self.height)
            .finish_non_exhaustive()
    }
}

impl ImageData {
    pub fn load(path: &Path) -> image::ImageResult<Self> {
        let img = image::open(path)?.to_rgb8();
        let (width, height) = img.dimensions();
        let pixels = img
            .pixels()
            .map(|p| {
                DVec3::new(
                    srgb_to_linear(p[0] as f64 / 255.0),
                    srgb_to_linear(p[1] as f64 / 255.0),
                    srgb_to_linear(p[2] as f64 / 255.0),
                )
            })
            .collect();
        Ok(ImageData { width, height, pixels })
    }

    fn sample(&self, uv: DVec2) -> DVec3 {
        let t = (uv + 1.0) * 0.5;
        let x = ((t.x * self.width as f64) as u32).min(self.width - 1);
        let y = (((1.0 - t.y) * self.height as f64) as u32).min(self.height - 1);
        self.pixels[(y * self.width + x) as usize]
    }
}
