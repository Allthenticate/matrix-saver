use std::process::Command;

pub const ATLAS_COLS: u32 = 16;
const FONT: &str = "Noto Sans Mono CJK JP";
const FALLBACK_FONT: &str = "DejaVu Sans Mono:bold";
const GLOW_ALPHA: f32 = 0.22;
const GLOW_OFFSETS: [(i32, i32); 8] = [(-1, 0), (1, 0), (0, -1), (0, 1), (-2, 0), (2, 0), (0, -2), (0, 2)];

/// Every glyph rasterized once into a grid of cell-sized tiles: R is coverage, G the head's glow alpha.
pub struct Atlas {
    pub cell_w: u32,
    pub cell_h: u32,
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
    chars: Vec<char>,
}

fn font_path(pattern: &str) -> Option<(String, u32)> {
    let out = Command::new("fc-match").args(["-f", "%{file}:%{index}", pattern]).output().ok()?;
    let text = String::from_utf8(out.stdout).ok()?;
    let (file, index) = text.rsplit_once(':')?;
    Some((file.to_string(), index.parse().ok()?))
}

fn load_font(px: f32) -> Result<fontdue::Font, String> {
    for pattern in [FONT, FALLBACK_FONT] {
        let Some((file, index)) = font_path(pattern) else { continue };
        let Ok(data) = std::fs::read(&file) else { continue };
        let settings = fontdue::FontSettings { collection_index: index, scale: px, ..Default::default() };
        if let Ok(font) = fontdue::Font::from_bytes(data, settings) {
            return Ok(font);
        }
    }
    Err("matrix-saver: no usable font from fc-match".into())
}

impl Atlas {
    pub fn new(chars: Vec<char>, font_px: u32) -> Result<Self, String> {
        let px = font_px as f32;
        let font = load_font(px)?;
        let cell_w = (px * 0.66).round() as u32;
        let cell_h = (px * 1.05).round() as u32;
        let rows = (chars.len() as u32).div_ceil(ATLAS_COLS);
        let (width, height) = (ATLAS_COLS * cell_w, rows * cell_h);
        let mut pixels = vec![0u8; (width * height * 2) as usize];
        let line = font.horizontal_line_metrics(px).ok_or("matrix-saver: font has no horizontal metrics")?;
        let line_height = line.ascent - line.descent;
        for (n, &ch) in chars.iter().enumerate() {
            let (metrics, bitmap) = font.rasterize(ch, px);
            let left = ((cell_w as f32 - metrics.advance_width) / 2.0).round() as i32 + metrics.xmin;
            let top = ((cell_h as f32 - line_height) / 2.0 + line.ascent).round() as i32
                - (metrics.ymin + metrics.height as i32);
            let coverage = |x: i32, y: i32| -> f32 {
                let (bx, by) = (x - left, y - top);
                if bx < 0 || by < 0 || bx >= metrics.width as i32 || by >= metrics.height as i32 {
                    return 0.0;
                }
                f32::from(bitmap[(by * metrics.width as i32 + bx) as usize]) / 255.0
            };
            let (ox, oy) = ((n as u32 % ATLAS_COLS) * cell_w, (n as u32 / ATLAS_COLS) * cell_h);
            for y in 0..cell_h as i32 {
                for x in 0..cell_w as i32 {
                    let clear: f32 =
                        GLOW_OFFSETS.iter().map(|(dx, dy)| 1.0 - GLOW_ALPHA * coverage(x - dx, y - dy)).product();
                    let at = (((oy + y as u32) * width + ox + x as u32) * 2) as usize;
                    pixels[at] = (coverage(x, y) * 255.0).round() as u8;
                    pixels[at + 1] = ((1.0 - clear) * 255.0).round() as u8;
                }
            }
        }
        Ok(Atlas { cell_w, cell_h, width, height, pixels, chars })
    }

    pub fn index(&self, ch: char) -> Option<u8> {
        self.chars.iter().position(|&c| c == ch).map(|i| i as u8)
    }
}
