use font8x8::{UnicodeFonts, BASIC_FONTS};

pub fn draw_text(buffer: &mut [u32], width: usize, x: usize, y: usize, text: &str, colour: u32, scale: usize,) {
    let height = buffer.len() / width;
    for (i, c) in text.chars().enumerate() {
        let Some(glyph) = BASIC_FONTS.get(c) else {
            continue;
        };
        let gx = x + i * 8 * scale;
        for (row, bits) in glyph.iter().enumerate() {
            for col in 0..8 {
                // Bit 0 is the leftmost pixel of the row
                if bits & (1 << col) == 0 {
                    continue;
                }
                for sy in 0..scale {
                    for sx in 0..scale {
                        let px = gx + col * scale + sx;
                        let py = y + row * scale + sy;
                        if px < width && py < height {
                            buffer[py * width + px] = colour;
                        }
                    }
                }
            }
        }
    }
}
