use font8x8::{UnicodeFonts, BASIC_FONTS};

pub fn draw_text(buffer: &mut [u32], width: usize, x: usize, y: usize, text: &str, colour: u32, scale: usize) {
    const LINE_HEIGHT: usize = 10; // 8 pixel glyphs plus 2 pixels of spacing
    let height = buffer.len() / width;
    let mut col = 0;
    let mut row = 0;

    for c in text.chars() {
        if c == '\n' {
            col = 0;
            row += 1;
            continue;
        }

        if let Some(glyph) = BASIC_FONTS.get(c) {
            let gx = x + col * 8 * scale;
            let gy = y + row * LINE_HEIGHT * scale;
            for (r, bits) in glyph.iter().enumerate() {
                for bit in 0..8 {
                    // Bit 0 is the leftmost pixel of the row
                    if bits & (1 << bit) == 0 {
                        continue;
                    }
                    for sy in 0..scale {
                        for sx in 0..scale {
                            let px = gx + bit * scale + sx;
                            let py = gy + r * scale + sy;
                            if px < width && py < height {
                                buffer[py * width + px] = colour;
                            }
                        }
                    }
                }
            }
        }
        col += 1;
    }
}

pub fn text_width(text: &str, scale: usize) -> usize {
    let longest_line = text.lines().map(|l| l.chars().count()).max().unwrap_or(0);
    longest_line * 8 * scale
}
