use font8x8::{UnicodeFonts, BASIC_FONTS};
use glam::{IVec2, USizeVec2};
use std::path::Path;
use std::sync::Arc;
use image::imageops::FilterType;
use image::RgbaImage;

pub const GLYPH_SIZE: usize = 8;
pub const LINE_HEIGHT: usize = 10;

#[allow(dead_code)]
#[derive(Clone, Copy)]
pub enum Anchor {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Center,
}

#[derive(Clone, Copy)]
pub struct TextStyle {
    pub colour: u32,
    pub scale: usize,
}

impl Default for TextStyle {
    fn default() -> Self {
        TextStyle {
            colour: 0xFFFFFF,
            scale: 1,
        }
    }
}

impl TextStyle {
    pub const LARGE: Self = Self {
        colour: 0xFFFFFF,
        scale: 2,
    };
}

#[derive(Clone)]
pub struct OverlayTexture {
    size: USizeVec2,
    pixels: Arc<[u32]>,
}

#[allow(dead_code)]
impl OverlayTexture {
    pub fn load(path: &Path) -> image::ImageResult<Self> {
        let img = image::open(path)?.to_rgba8();
        Ok(Self::from_rgba(&img))
    }

    pub fn load_scaled(path: &Path, scale: f64, filter: FilterType) -> image::ImageResult<Self> {
        let img = image::open(path)?;
        let width = ((img.width() as f64 * scale).round() as u32).max(1);
        let height = ((img.height() as f64 * scale).round() as u32).max(1);
        let img = img.resize_exact(width, height, filter).to_rgba8();
        Ok(Self::from_rgba(&img))
    }

    pub fn load_sized(path: &Path, width: u32, height: u32, filter: FilterType) -> image::ImageResult<Self> {
        let img = image::open(path)?
            .resize_exact(width.max(1), height.max(1), filter)
            .to_rgba8();
        Ok(Self::from_rgba(&img))
    }

    fn from_rgba(img: &RgbaImage) -> Self {
        let (width, height) = img.dimensions();
        let pixels = img
            .pixels()
            .map(|p| {
                let [r, g, b, a] = p.0;
                u32::from_be_bytes([a, r, g, b])
            })
            .collect();
        Self {
            size: USizeVec2::new(width as usize, height as usize),
            pixels,
        }
    }

    pub fn size(&self) -> USizeVec2 {
        self.size
    }
}

#[allow(dead_code)]
enum Content {
    Text { text: String, style: TextStyle },
    Rect { size: USizeVec2, colour: u32, alpha: u8 },
    Texture(OverlayTexture),
}

struct Element {
    content: Content,
    anchor: Anchor,
    offset: IVec2,
}

pub struct Overlay {
    pub size: USizeVec2,
    elements: Vec<Element>,
}

#[allow(dead_code)]
impl Overlay {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            size: USizeVec2::new(width, height),
            elements: Vec::new(),
        }
    }

    pub fn text(&mut self, anchor: Anchor, offset: IVec2, text: impl Into<String>, style: TextStyle) {
        self.elements.push(Element {
            content: Content::Text { text: text.into(), style },
            anchor,
            offset,
        });
    }

    pub fn rect(&mut self, anchor: Anchor, offset: IVec2, size: USizeVec2, colour: u32, alpha: u8) {
        self.elements.push(Element {
            content: Content::Rect { size, colour, alpha },
            anchor,
            offset,
        });
    }

    pub fn text_box(&mut self, anchor: Anchor, offset: IVec2, text: &str, style: TextStyle, padding: usize) {
        let size = text_size(text, style.scale) + USizeVec2::splat(padding * 2);
        self.rect(anchor, offset, size, 0x000000, 180);

        // Corner offsets point inwards, so adding padding works for all corners
        let text_offset = match anchor {
            Anchor::Center => offset,
            _ => offset + IVec2::splat(padding as i32),
        };
        self.text(anchor, text_offset, text, style);
    }

    pub fn texture(&mut self, anchor: Anchor, offset: IVec2, image: &OverlayTexture) {
        self.elements.push(Element {
            content: Content::Texture(image.clone()),
            anchor,
            offset,
        });
    }

    pub fn render(&mut self, buffer: &mut [u32]) {
        debug_assert_eq!(buffer.len(), self.size.x * self.size.y);

        for elem in &self.elements {
            let size = match &elem.content {
                Content::Text { text, style } => text_size(text, style.scale),
                Content::Rect { size, .. } => *size,
                Content::Texture(image) => image.size(),
            };
            let pos = resolve(elem.anchor, elem.offset, size, self.size);

            match &elem.content {
                Content::Text { text, style } => {
                    draw_text(buffer, self.size, pos, text, style.colour, style.scale);
                }
                Content::Rect { size, colour, alpha } => {
                    draw_rect(buffer, self.size, pos, *size, *colour, *alpha);
                }
                Content::Texture(image) => {
                    draw_texture(buffer, self.size, pos, image);
                }
            }
        }

        self.elements.clear();
    }
}

fn resolve(anchor: Anchor, offset: IVec2, size: USizeVec2, screen: USizeVec2) -> IVec2 {
    let free = screen.as_ivec2() - size.as_ivec2();
    match anchor {
        Anchor::TopLeft => offset,
        Anchor::TopRight => IVec2::new(free.x - offset.x, offset.y),
        Anchor::BottomLeft => IVec2::new(offset.x, free.y - offset.y),
        Anchor::BottomRight => free - offset,
        Anchor::Center => free / 2 + offset,
    }
}

fn draw_text(buffer: &mut [u32], size: USizeVec2, pos: IVec2, text: &str, colour: u32, scale: usize) {
    let (width, height) = (size.x as i32, size.y as i32);
    let s = scale as i32;
    let glyph_step = GLYPH_SIZE as i32 * s;
    let line_step = LINE_HEIGHT as i32 * s;

    let mut cursor = pos;

    for c in text.chars() {
        if c == '\n' {
            cursor.x = pos.x;
            cursor.y += line_step;
            continue;
        }

        if let Some(glyph) = BASIC_FONTS.get(c) {
            for (r, bits) in glyph.iter().enumerate() {
                for bit in 0..8 {
                    if bits & (1 << bit) == 0 {
                        continue;
                    }
                    let base = cursor + IVec2::new(bit * s, r as i32 * s);
                    for sy in 0..s {
                        for sx in 0..s {
                            let p = base + IVec2::new(sx, sy);
                            if p.x >= 0 && p.x < width && p.y >= 0 && p.y < height {
                                buffer[p.y as usize * size.x + p.x as usize] = colour;
                            }
                        }
                    }
                }
            }
        }
        cursor.x += glyph_step;
    }
}

pub fn text_width(text: &str, scale: usize) -> usize {
    let longest_line = text.lines().map(|l| l.chars().count()).max().unwrap_or(0);
    longest_line * GLYPH_SIZE * scale
}

pub fn text_height(text: &str, scale: usize) -> usize {
    let lines = text.lines().count();
    if lines == 0 {
        return 0;
    }
    ((lines - 1) * LINE_HEIGHT + GLYPH_SIZE) * scale
}

pub fn text_size(text: &str, scale: usize) -> USizeVec2 {
    USizeVec2::new(text_width(text, scale), text_height(text, scale))
}

fn blend(dst: u32, src: u32, alpha: u8) -> u32 {
    let a = alpha as u32;
    let channel = |shift: u32| {
        let s = (src >> shift) & 0xFF;
        let d = (dst >> shift) & 0xFF;
        ((s * a + d * (255 - a)) / 255) << shift
    };
    channel(16) | channel(8) | channel(0)
}

fn draw_rect(buffer: &mut [u32], screen: USizeVec2, pos: IVec2, size: USizeVec2, colour: u32, alpha: u8) {
    let start = pos.max(IVec2::ZERO);
    let end = (pos + size.as_ivec2()).min(screen.as_ivec2());
    if start.x >= end.x || start.y >= end.y {
        return;
    }

    for y in start.y as usize..end.y as usize {
        let row = y * screen.x;
        for pixel in &mut buffer[row + start.x as usize..row + end.x as usize] {
            *pixel = blend(*pixel, colour, alpha);
        }
    }
}

fn draw_texture(buffer: &mut [u32], size: USizeVec2, pos: IVec2, image: &OverlayTexture) {
    let (w, h) = (image.size.x as i32, image.size.y as i32);

    // Visible region in image coordinates (clipped against the screen edges)
    let x0 = (-pos.x).max(0);
    let y0 = (-pos.y).max(0);
    let x1 = (size.x as i32 - pos.x).min(w);
    let y1 = (size.y as i32 - pos.y).min(h);
    if x0 >= x1 || y0 >= y1 {
        return;
    }

    for iy in y0..y1 {
        let src_row = iy as usize * image.size.x;
        let dst_row = (pos.y + iy) as usize * size.x;
        for ix in x0..x1 {
            let src = image.pixels[src_row + ix as usize];
            if src >> 24 < 128 {
                continue;
            }
            buffer[dst_row + (pos.x + ix) as usize] = src & 0x00FF_FFFF;
        }
    }
}
