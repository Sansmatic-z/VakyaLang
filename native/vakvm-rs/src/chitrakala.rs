// चित्रकला — Rust port of `runtime/src/bridge/chitrakala/`.
//
// Faithful port of the pure-Python pixel engine: colors.py, pixel_engine.py,
// primitives.py, bitmap_font.py, effects.py and png_encoder.py. Every
// algorithm (Bresenham lines, midpoint circles, scanline polygon fill,
// bitmap-font text with Devanagari attaching marks, rotate/kaleidoscope,
// mandala patterns) matches the Python implementation line for line so
// programs produce pixel-identical canvases on both runtimes.
//
// PNG notes: `save_png` writes a valid zlib stream using DEFLATE "stored"
// blocks (no compression) — decodable by Python's `zlib.decompress` and by
// this module's own inflate. `load_png` mirrors the Python loader exactly,
// including its simplified filter handling (filter bytes are skipped, not
// unfiltered), so both runtimes agree on the pixels they read back.

use std::cell::RefCell;
use std::rc::Rc;

use crate::vm::VmError;

/// RGB(A) color, mirroring Python `ChitraColor`.
#[derive(Debug, Clone, PartialEq)]
pub struct ChitraColor {
    pub r: i64,
    pub g: i64,
    pub b: i64,
    pub a: i64,
}

impl ChitraColor {
    pub fn new(r: i64, g: i64, b: i64) -> Result<Self, VmError> {
        Self::with_alpha(r, g, b, 255)
    }

    pub fn with_alpha(r: i64, g: i64, b: i64, a: i64) -> Result<Self, VmError> {
        for value in [r, g, b, a] {
            if !(0..=255).contains(&value) {
                return Err(VmError::Io(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!("Color value must be 0-255, got {value}"),
                )));
            }
        }
        Ok(Self { r, g, b, a })
    }

    pub fn from_hex(hex_color: &str) -> Result<Self, VmError> {
        let hex = hex_color.strip_prefix('#').unwrap_or(hex_color);
        let parse_pair = |range: std::ops::Range<usize>| -> Result<i64, VmError> {
            if range.end > hex.len() {
                return Err(VmError::Io(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!("Invalid hex color: {hex_color}"),
                )));
            }
            i64::from_str_radix(&hex[range], 16).map_err(|_| {
                VmError::Io(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!("Invalid hex color: {hex_color}"),
                ))
            })
        };
        if hex.len() == 6 {
            let r = parse_pair(0..2)?;
            let g = parse_pair(2..4)?;
            let b = parse_pair(4..6)?;
            return Self::new(r, g, b);
        }
        if hex.len() == 8 {
            let r = parse_pair(0..2)?;
            let g = parse_pair(2..4)?;
            let b = parse_pair(4..6)?;
            let a = parse_pair(6..8)?;
            return Self::with_alpha(r, g, b, a);
        }
        Err(VmError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("Invalid hex color: {hex_color}"),
        )))
    }

    /// Python `repr(ChitraColor(...))`.
    pub fn repr(&self) -> String {
        format!("ChitraColor({}, {}, {}, {})", self.r, self.g, self.b, self.a)
    }
}

/// Raw pixel buffer, mirroring Python `ChitraCanvas`.
#[derive(Debug, Clone)]
pub struct ChitraCanvas {
    pub width: i64,
    pub height: i64,
    pub background: ChitraColor,
    pub pixels: Vec<ChitraColor>,
}

impl ChitraCanvas {
    pub fn new(width: i64, height: i64, background: Option<ChitraColor>) -> Result<Self, VmError> {
        if width <= 0 || height <= 0 {
            return Err(VmError::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("Canvas dimensions must be positive, got {width}x{height}"),
            )));
        }
        let background = background.unwrap_or_else(|| ChitraColor { r: 255, g: 255, b: 255, a: 255 });
        Ok(Self {
            width,
            height,
            background: background.clone(),
            pixels: vec![background; (width * height) as usize],
        })
    }

    fn index(&self, x: i64, y: i64) -> Result<usize, VmError> {
        if !(0..self.width).contains(&x) || !(0..self.height).contains(&y) {
            return Err(VmError::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("Pixel ({x}, {y}) out of bounds [{}x{}]", self.width, self.height),
            )));
        }
        Ok((y * self.width + x) as usize)
    }

    pub fn get_pixel(&self, x: i64, y: i64) -> Result<ChitraColor, VmError> {
        let idx = self.index(x, y)?;
        Ok(self.pixels[idx].clone())
    }

    /// Out-of-bounds pixels are clipped silently (Python `set_pixel`).
    pub fn set_pixel(&mut self, x: i64, y: i64, color: ChitraColor) {
        if !(0..self.width).contains(&x) || !(0..self.height).contains(&y) {
            return;
        }
        if let Ok(idx) = self.index(x, y) {
            self.pixels[idx] = color;
        }
    }

    pub fn fill(&mut self, color: ChitraColor) {
        self.pixels = vec![color; (self.width * self.height) as usize];
    }

    pub fn fill_rectangle(&mut self, x: i64, y: i64, w: i64, h: i64, color: ChitraColor) {
        let mut cy = y;
        while cy < y + h {
            let mut cx = x;
            while cx < x + w {
                if cx >= 0 && cx < self.width && cy >= 0 && cy < self.height {
                    self.set_pixel(cx, cy, color.clone());
                }
                cx += 1;
            }
            cy += 1;
        }
    }

    pub fn repr(&self) -> String {
        format!("ChitraCanvas({}x{})", self.width, self.height)
    }
}

// ── colors.py ────────────────────────────────────────────────────────────────

/// Traditional Sanskrit color names in dict insertion order (parity matters:
/// `_chitra_colors` returns them in this exact order).
const VARNAS: &[(&str, (i64, i64, i64))] = &[
    ("श्वेत", (255, 255, 255)),
    ("krishna", (0, 0, 0)),
    ("rakta", (255, 0, 0)),
    ("harita", (0, 255, 0)),
    ("nila", (0, 0, 255)),
    ("pita", (255, 255, 0)),
    ("pingala", (255, 128, 0)),
    ("dhoomra", (128, 128, 128)),
    ("aruna", (218, 138, 103)),
    ("kapila", (165, 107, 82)),
    ("shyama", (60, 60, 90)),
    ("padma", (255, 182, 193)),
    ("kumkuma", (255, 99, 71)),
    ("kasaya", (139, 69, 19)),
    ("hari", (0, 128, 0)),
    ("indragopa", (220, 20, 60)),
    ("jamuna", (65, 105, 225)),
    ("tapta", (255, 215, 0)),
    ("rajata", (192, 192, 192)),
    ("swarna", (255, 215, 0)),
    ("mrinala", (255, 250, 240)),
    ("manjishtha", (227, 38, 54)),
    ("nilotpala", (60, 80, 120)),
    ("palasha", (255, 127, 80)),
    ("parpata", (255, 239, 213)),
    ("neela", (0, 0, 139)),
    ("rakta_pita", (255, 128, 0)),
    ("shweta_nila", (173, 216, 230)),
    ("harita_nila", (0, 128, 128)),
];

/// English aliases in insertion order.
const ENGLISH_ALIASES: &[(&str, &str)] = &[
    ("white", "श्वेत"),
    ("shweta", "श्वेत"),
    ("black", "krishna"),
    ("red", "rakta"),
    ("rakta", "rakta"),
    ("green", "harita"),
    ("harita", "harita"),
    ("blue", "nila"),
    ("nila", "nila"),
    ("yellow", "pita"),
    ("pita", "pita"),
    ("orange", "pingala"),
    ("pingala", "pingala"),
    ("gray", "dhoomra"),
    ("grey", "dhoomra"),
    ("dhoomra", "dhoomra"),
    ("pink", "padma"),
    ("brown", "kapila"),
    ("purple", "shyama"),
    ("gold", "swarna"),
    ("silver", "rajata"),
];

fn unknown_color(name: &str) -> VmError {
    VmError::Io(std::io::Error::new(
        std::io::ErrorKind::InvalidData,
        format!("Unknown color: {name}. Use list_colors() to see available colors."),
    ))
}

/// Python `get_color` — direct lookup, then alias, then hex.
pub fn get_color(name: &str) -> Result<ChitraColor, VmError> {
    if let Some((_, (r, g, b))) = VARNAS.iter().find(|(key, _)| *key == name) {
        return ChitraColor::new(*r, *g, *b);
    }
    let lowered = name.to_lowercase();
    if let Some((_, sanskrit)) = ENGLISH_ALIASES.iter().find(|(key, _)| *key == lowered) {
        return get_color(sanskrit);
    }
    if name.starts_with('#') {
        return ChitraColor::from_hex(name);
    }
    Err(unknown_color(name))
}

/// Python `list_colors` — VARNAS keys then ENGLISH_ALIASES keys.
pub fn list_colors() -> Vec<String> {
    let mut names: Vec<String> = VARNAS.iter().map(|(name, _)| name.to_string()).collect();
    names.extend(ENGLISH_ALIASES.iter().map(|(name, _)| name.to_string()));
    names
}

// ── primitives.py ────────────────────────────────────────────────────────────

pub fn draw_point(canvas: &mut ChitraCanvas, x: i64, y: i64, color: ChitraColor) {
    canvas.set_pixel(x, y, color);
}

pub fn draw_line(canvas: &mut ChitraCanvas, mut x0: i64, mut y0: i64, x1: i64, y1: i64, color: ChitraColor) {
    // Bresenham's Line Algorithm (all octants).
    let dx = (x1 - x0).abs();
    let dy = (y1 - y0).abs();
    let sx: i64 = if x0 < x1 { 1 } else { -1 };
    let sy: i64 = if y0 < y1 { 1 } else { -1 };
    let mut err = dx - dy;
    loop {
        canvas.set_pixel(x0, y0, color.clone());
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 > -dy {
            err -= dy;
            x0 += sx;
        }
        if e2 < dx {
            err += dx;
            y0 += sy;
        }
    }
}

pub fn draw_circle(canvas: &mut ChitraCanvas, cx: i64, cy: i64, radius: i64, color: ChitraColor, fill: bool) {
    if fill {
        // Fill the circle by testing every offset pixel.
        let mut y = -radius;
        while y <= radius {
            let mut x = -radius;
            while x <= radius {
                if x * x + y * y <= radius * radius {
                    canvas.set_pixel(cx + x, cy + y, color.clone());
                }
                x += 1;
            }
            y += 1;
        }
    } else {
        // Midpoint Circle Algorithm (outline).
        let mut x = radius;
        let mut y: i64 = 0;
        let mut err: i64 = 0;
        while x >= y {
            canvas.set_pixel(cx + x, cy + y, color.clone());
            canvas.set_pixel(cx + y, cy + x, color.clone());
            canvas.set_pixel(cx - y, cy + x, color.clone());
            canvas.set_pixel(cx - x, cy + y, color.clone());
            canvas.set_pixel(cx - x, cy - y, color.clone());
            canvas.set_pixel(cx - y, cy - y, color.clone());
            canvas.set_pixel(cx + y, cy - x, color.clone());
            canvas.set_pixel(cx + x, cy - y, color.clone());
            y += 1;
            err += 1 + 2 * y;
            if 2 * (err - x) + 1 > 0 {
                x -= 1;
                err += 1 - 2 * x;
            }
        }
    }
}

pub fn draw_rectangle(canvas: &mut ChitraCanvas, x: i64, y: i64, w: i64, h: i64, color: ChitraColor, fill: bool) {
    if fill {
        canvas.fill_rectangle(x, y, w, h, color);
    } else {
        draw_line(canvas, x, y, x + w, y, color.clone());
        draw_line(canvas, x + w, y, x + w, y + h, color.clone());
        draw_line(canvas, x + w, y + h, x, y + h, color.clone());
        draw_line(canvas, x, y + h, x, y, color);
    }
}

pub fn draw_polygon(canvas: &mut ChitraCanvas, points: &[(i64, i64)], color: ChitraColor, fill: bool) -> Result<(), VmError> {
    if points.len() < 3 {
        return Err(VmError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "Polygon needs at least 3 points",
        )));
    }
    if fill {
        fill_polygon_scanline(canvas, points, color);
    } else {
        for i in 0..points.len() {
            let (x0, y0) = points[i];
            let (x1, y1) = points[(i + 1) % points.len()];
            draw_line(canvas, x0, y0, x1, y1, color.clone());
        }
    }
    Ok(())
}

fn fill_polygon_scanline(canvas: &mut ChitraCanvas, points: &[(i64, i64)], color: ChitraColor) {
    if points.is_empty() {
        return;
    }
    let min_y = points.iter().map(|p| p.1).min().unwrap_or(0);
    let max_y = points.iter().map(|p| p.1).max().unwrap_or(0);

    let mut y = min_y;
    while y <= max_y {
        let mut intersections: Vec<i64> = Vec::new();
        for i in 0..points.len() {
            let (x0, y0) = points[i];
            let (x1, y1) = points[(i + 1) % points.len()];
            if y0.min(y1) <= y && y < y0.max(y1) {
                let x = if y1 != y0 {
                    x0 + (y - y0) * (x1 - x0) / (y1 - y0)
                } else {
                    x0
                };
                intersections.push(x);
            }
        }
        intersections.sort_unstable();
        let mut i = 0;
        while intersections.len() >= 2 && i + 1 < intersections.len() {
            let mut x = intersections[i];
            while x <= intersections[i + 1] {
                canvas.set_pixel(x, y, color.clone());
                x += 1;
            }
            i += 2;
        }
        y += 1;
    }
}

// ── bitmap_font.py ───────────────────────────────────────────────────────────

/// 8x8 bitmap font (ASCII subset + Devanagari additive glyphs), transcribed
/// exactly from `bitmap_font.py` FONT_8x8 / DEVANAGARI_8x8.
fn font_glyph(code: u32) -> Option<[u8; 8]> {
    Some(match code {
        0x20 => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00], // ' '
        0x21 => [0x18, 0x18, 0x18, 0x18, 0x18, 0x00, 0x18, 0x00], // !
        0x22 => [0x36, 0x36, 0x36, 0x00, 0x00, 0x00, 0x00, 0x00], // "
        0x23 => [0x00, 0x36, 0x3F, 0x36, 0x3F, 0x36, 0x00, 0x00], // #
        0x24 => [0x18, 0x3E, 0x60, 0x3C, 0x06, 0x7C, 0x18, 0x00], // $
        0x25 => [0x00, 0x66, 0x6C, 0x18, 0x30, 0x66, 0x00, 0x00], // %
        0x26 => [0x1C, 0x36, 0x1C, 0x2A, 0x66, 0x5A, 0x00, 0x00], // &
        0x27 => [0x18, 0x18, 0x18, 0x00, 0x00, 0x00, 0x00, 0x00], // '
        0x28 => [0x30, 0x60, 0x60, 0x60, 0x60, 0x30, 0x00, 0x00], // (
        0x29 => [0x0C, 0x06, 0x06, 0x06, 0x06, 0x0C, 0x00, 0x00], // )
        0x2A => [0x00, 0x66, 0x3C, 0xFF, 0x3C, 0x66, 0x00, 0x00], // *
        0x2B => [0x00, 0x18, 0x18, 0x7E, 0x18, 0x18, 0x00, 0x00], // +
        0x2C => [0x00, 0x00, 0x00, 0x00, 0x18, 0x18, 0x30, 0x00], // ,
        0x2D => [0x00, 0x00, 0x00, 0x7E, 0x00, 0x00, 0x00, 0x00], // -
        0x2E => [0x00, 0x00, 0x00, 0x00, 0x00, 0x18, 0x18, 0x00], // .
        0x2F => [0x00, 0x06, 0x0C, 0x18, 0x30, 0x60, 0x00, 0x00], // /
        0x30 => [0x3C, 0x66, 0x6E, 0x76, 0x66, 0x3C, 0x00, 0x00], // 0
        0x31 => [0x18, 0x38, 0x18, 0x18, 0x18, 0x7E, 0x00, 0x00], // 1
        0x32 => [0x3C, 0x66, 0x06, 0x18, 0x30, 0x7E, 0x00, 0x00], // 2
        0x33 => [0x3C, 0x66, 0x06, 0x1C, 0x06, 0x3C, 0x00, 0x00], // 3
        0x34 => [0x0C, 0x1C, 0x36, 0x66, 0x7F, 0x06, 0x00, 0x00], // 4
        0x35 => [0x7E, 0x60, 0x7C, 0x06, 0x66, 0x3C, 0x00, 0x00], // 5
        0x36 => [0x3C, 0x66, 0x60, 0x7C, 0x66, 0x3C, 0x00, 0x00], // 6
        0x37 => [0x7E, 0x66, 0x0C, 0x18, 0x18, 0x18, 0x00, 0x00], // 7
        0x38 => [0x3C, 0x66, 0x3C, 0x66, 0x66, 0x3C, 0x00, 0x00], // 8
        0x39 => [0x3C, 0x66, 0x66, 0x3E, 0x06, 0x3C, 0x00, 0x00], // 9
        0x41 => [0x18, 0x3C, 0x66, 0x66, 0x7F, 0x66, 0x00, 0x00], // A
        0x42 => [0x7C, 0x66, 0x7C, 0x66, 0x66, 0x7C, 0x00, 0x00], // B
        0x43 => [0x3C, 0x66, 0x60, 0x60, 0x66, 0x3C, 0x00, 0x00], // C
        0x44 => [0x78, 0x6C, 0x66, 0x66, 0x6C, 0x78, 0x00, 0x00], // D
        0x45 => [0x7E, 0x60, 0x7C, 0x60, 0x60, 0x7E, 0x00, 0x00], // E
        0x46 => [0x7E, 0x60, 0x7C, 0x60, 0x60, 0x60, 0x00, 0x00], // F
        0x47 => [0x3C, 0x66, 0x60, 0x6E, 0x66, 0x3C, 0x00, 0x00], // G
        0x48 => [0x66, 0x66, 0x7E, 0x66, 0x66, 0x66, 0x00, 0x00], // H
        0x49 => [0x3C, 0x18, 0x18, 0x18, 0x18, 0x3C, 0x00, 0x00], // I
        0x4A => [0x06, 0x06, 0x06, 0x06, 0x66, 0x3C, 0x00, 0x00], // J
        0x4B => [0x66, 0x6C, 0x78, 0x78, 0x6C, 0x66, 0x00, 0x00], // K
        0x4C => [0x60, 0x60, 0x60, 0x60, 0x60, 0x7E, 0x00, 0x00], // L
        0x4D => [0x63, 0x77, 0x7F, 0x6B, 0x63, 0x63, 0x00, 0x00], // M
        0x4E => [0x66, 0x76, 0x7E, 0x7E, 0x66, 0x66, 0x00, 0x00], // N
        0x4F => [0x3C, 0x66, 0x66, 0x66, 0x66, 0x3C, 0x00, 0x00], // O
        0x50 => [0x7C, 0x66, 0x7C, 0x60, 0x60, 0x60, 0x00, 0x00], // P
        0x51 => [0x3C, 0x66, 0x66, 0x66, 0x66, 0x3C, 0x06, 0x00], // Q
        0x52 => [0x7C, 0x66, 0x7C, 0x78, 0x6C, 0x66, 0x00, 0x00], // R
        0x53 => [0x3C, 0x66, 0x60, 0x3C, 0x06, 0x3C, 0x00, 0x00], // S
        0x54 => [0x7E, 0x18, 0x18, 0x18, 0x18, 0x18, 0x00, 0x00], // T
        0x55 => [0x66, 0x66, 0x66, 0x66, 0x66, 0x3C, 0x00, 0x00], // U
        0x56 => [0x66, 0x66, 0x66, 0x66, 0x3C, 0x18, 0x00, 0x00], // V
        0x57 => [0x63, 0x63, 0x6B, 0x7F, 0x77, 0x63, 0x00, 0x00], // W
        0x58 => [0x66, 0x66, 0x3C, 0x3C, 0x66, 0x66, 0x00, 0x00], // X
        0x59 => [0x66, 0x66, 0x66, 0x3C, 0x18, 0x18, 0x00, 0x00], // Y
        0x5A => [0x7E, 0x0C, 0x18, 0x30, 0x60, 0x7E, 0x00, 0x00], // Z
        0x3A => [0x00, 0x00, 0x18, 0x00, 0x00, 0x18, 0x00, 0x00], // :
        0x3B => [0x00, 0x00, 0x18, 0x00, 0x00, 0x18, 0x18, 0x30], // ;
        0x3C => [0x0C, 0x18, 0x30, 0x30, 0x18, 0x0C, 0x00, 0x00], // <
        0x3D => [0x00, 0x00, 0x7E, 0x00, 0x7E, 0x00, 0x00, 0x00], // =
        0x3E => [0x30, 0x18, 0x0C, 0x0C, 0x18, 0x30, 0x00, 0x00], // >
        0x3F => [0x3C, 0x66, 0x06, 0x18, 0x00, 0x18, 0x00, 0x00], // ?
        0x40 => [0x3C, 0x66, 0x6E, 0x6E, 0x60, 0x3C, 0x00, 0x00], // @
        0x5B => [0x3C, 0x60, 0x60, 0x60, 0x60, 0x3C, 0x00, 0x00], // [
        0x5D => [0x3C, 0x06, 0x06, 0x06, 0x06, 0x3C, 0x00, 0x00], // ]
        0x5E => [0x18, 0x3C, 0x66, 0x00, 0x00, 0x00, 0x00, 0x00], // ^
        0x5F => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x7E], // _
        0x60 => [0x18, 0x18, 0x0C, 0x00, 0x00, 0x00, 0x00, 0x00], // `
        0x61 => [0x00, 0x00, 0x3C, 0x06, 0x3E, 0x66, 0x00, 0x00], // a
        0x62 => [0x60, 0x60, 0x7C, 0x66, 0x66, 0x7C, 0x00, 0x00], // b
        0x63 => [0x00, 0x00, 0x3C, 0x60, 0x60, 0x3C, 0x00, 0x00], // c
        0x64 => [0x06, 0x06, 0x3E, 0x66, 0x66, 0x3E, 0x00, 0x00], // d
        0x65 => [0x00, 0x00, 0x3C, 0x7E, 0x60, 0x3C, 0x00, 0x00], // e
        0x66 => [0x1C, 0x36, 0x30, 0x7C, 0x30, 0x30, 0x00, 0x00], // f
        0x67 => [0x00, 0x00, 0x3E, 0x66, 0x66, 0x3E, 0x06, 0x3C], // g
        0x68 => [0x60, 0x60, 0x7C, 0x66, 0x66, 0x66, 0x00, 0x00], // h
        0x69 => [0x18, 0x00, 0x38, 0x18, 0x18, 0x3C, 0x00, 0x00], // i
        0x6A => [0x06, 0x00, 0x0E, 0x06, 0x06, 0x06, 0x66, 0x3C], // j
        0x6B => [0x60, 0x60, 0x66, 0x6C, 0x78, 0x66, 0x00, 0x00], // k
        0x6C => [0x38, 0x18, 0x18, 0x18, 0x18, 0x3C, 0x00, 0x00], // l
        0x6D => [0x00, 0x00, 0x66, 0x7F, 0x6B, 0x63, 0x00, 0x00], // m
        0x6E => [0x00, 0x00, 0x7C, 0x66, 0x66, 0x66, 0x00, 0x00], // n
        0x6F => [0x00, 0x00, 0x3C, 0x66, 0x66, 0x3C, 0x00, 0x00], // o
        0x70 => [0x00, 0x00, 0x7C, 0x66, 0x7C, 0x60, 0x60, 0x60], // p
        0x71 => [0x00, 0x00, 0x3E, 0x66, 0x3E, 0x06, 0x06, 0x06], // q
        0x72 => [0x00, 0x00, 0x66, 0x6C, 0x60, 0x60, 0x00, 0x00], // r
        0x73 => [0x00, 0x00, 0x3E, 0x60, 0x3C, 0x06, 0x7C, 0x00], // s
        0x74 => [0x30, 0x30, 0x7C, 0x30, 0x30, 0x1C, 0x00, 0x00], // t
        0x75 => [0x00, 0x00, 0x66, 0x66, 0x66, 0x3E, 0x00, 0x00], // u
        0x76 => [0x00, 0x00, 0x66, 0x66, 0x3C, 0x18, 0x00, 0x00], // v
        0x77 => [0x00, 0x00, 0x63, 0x6B, 0x7F, 0x36, 0x00, 0x00], // w
        0x78 => [0x00, 0x00, 0x66, 0x3C, 0x3C, 0x66, 0x00, 0x00], // x
        0x79 => [0x00, 0x00, 0x66, 0x66, 0x3E, 0x06, 0x3C, 0x00], // y
        0x7A => [0x00, 0x00, 0x7E, 0x0C, 0x18, 0x7E, 0x00, 0x00], // z
        0x7B => [0x1E, 0x30, 0x30, 0xE0, 0x30, 0x1E, 0x00, 0x00], // {
        0x7C => [0x18, 0x18, 0x18, 0x00, 0x18, 0x18, 0x18, 0x00], // |
        0x7D => [0x78, 0x0C, 0x0C, 0x07, 0x0C, 0x78, 0x00, 0x00], // }
        0x7E => [0x00, 0x00, 0x66, 0x99, 0x00, 0x00, 0x00, 0x00], // ~
        // Devanagari additive glyphs (mirror DEVANAGARI_8x8).
        0x0915 => [0x7E, 0x30, 0x30, 0x3C, 0x36, 0x66, 0x66, 0x00], // क
        0x091A => [0x7E, 0x06, 0x1C, 0x30, 0x60, 0x66, 0x3C, 0x00], // च
        0x0924 => [0x7E, 0x18, 0x18, 0x18, 0x18, 0x18, 0x1C, 0x00], // त
        0x0926 => [0x7E, 0x0C, 0x18, 0x3C, 0x66, 0x66, 0x3C, 0x00], // द
        0x0928 => [0x7E, 0x66, 0x06, 0x3E, 0x66, 0x66, 0x66, 0x00], // न
        0x092A => [0x7E, 0x66, 0x66, 0x7E, 0x60, 0x60, 0x60, 0x00], // प
        0x092E => [0x7E, 0x63, 0x77, 0x7F, 0x6B, 0x63, 0x63, 0x00], // म
        0x0930 => [0x7E, 0x06, 0x1E, 0x06, 0x06, 0x0C, 0x38, 0x00], // र
        0x0932 => [0x7E, 0x30, 0x30, 0x30, 0x36, 0x36, 0x1C, 0x00], // ल
        0x0935 => [0x7E, 0x00, 0x66, 0x66, 0x7E, 0x0C, 0x18, 0x00], // व
        0x0936 => [0x7E, 0x66, 0x66, 0x7E, 0x18, 0x18, 0x3C, 0x00], // श
        0x0938 => [0x7E, 0x60, 0x60, 0x7C, 0x06, 0x66, 0x3C, 0x00], // स
        0x093E => [0x00, 0x00, 0x06, 0x06, 0x06, 0x06, 0x3E, 0x00], // ा
        0x093F => [0x18, 0x0C, 0x18, 0x18, 0x18, 0x18, 0x18, 0x00], // ि
        0x0947 => [0x18, 0x3C, 0x18, 0x00, 0x00, 0x00, 0x00, 0x00], // े
        0x094D => [0x00, 0x00, 0x00, 0x00, 0x00, 0x3C, 0x3C, 0x00], // ्
        _ => return None,
    })
}

/// Devanagari attaching marks with their (x, y) offsets.
fn attachment_offset(ch: char) -> Option<(i64, i64)> {
    match ch {
        'ा' => Some((6, 0)),
        'ि' => Some((-2, 0)),
        'े' => Some((0, -1)),
        '्' => Some((0, 2)),
        _ => None,
    }
}

fn render_char_scaled(canvas: &mut ChitraCanvas, x: i64, y: i64, ch: char, color: &ChitraColor, scale: i64) {
    let bitmap = font_glyph(ch as u32).unwrap_or([0u8; 8]);
    if scale == 1 {
        for (row_idx, row_data) in bitmap.iter().enumerate() {
            for col in 0..8u32 {
                if row_data & (0x80u8 >> col) != 0 {
                    canvas.set_pixel(x + col as i64, y + row_idx as i64, color.clone());
                }
            }
        }
        return;
    }
    for (row_idx, row_data) in bitmap.iter().enumerate() {
        for col in 0..8u32 {
            if row_data & (0x80u8 >> col) != 0 {
                for sy in 0..scale {
                    for sx in 0..scale {
                        canvas.set_pixel(
                            x + col as i64 * scale + sx,
                            y + row_idx as i64 * scale + sy,
                            color.clone(),
                        );
                    }
                }
            }
        }
    }
}

fn measure_text(text: &str) -> (i64, i64) {
    let char_width: i64 = 8;
    let char_height: i64 = 8;
    let mut max_width: i64 = 0;
    let mut current_width: i64 = 0;
    let mut lines: i64 = 1;
    for ch in text.chars() {
        if ch == '\n' {
            max_width = max_width.max(current_width);
            current_width = 0;
            lines += 1;
            continue;
        }
        if ch == ' ' {
            current_width += char_width;
            continue;
        }
        if attachment_offset(ch).is_some() {
            continue;
        }
        current_width += char_width;
    }
    max_width = max_width.max(current_width);
    (max_width, lines * char_height)
}

pub fn draw_text(canvas: &mut ChitraCanvas, x: i64, y: i64, text: &str, color: ChitraColor, scale: i64) {
    let char_width: i64 = 8;
    let char_height: i64 = 8;
    let mut current_x = x;
    let mut current_y = y;
    let mut last_base_x = x;
    for ch in text.chars() {
        if ch == '\n' {
            current_x = x;
            current_y += char_height * scale;
            last_base_x = x;
            continue;
        }
        if ch == ' ' {
            current_x += char_width * scale;
            last_base_x = current_x;
            continue;
        }
        let advance = char_width * scale;
        if let Some((offset_x, offset_y)) = attachment_offset(ch) {
            let draw_x = last_base_x + offset_x * scale;
            let draw_y = current_y + offset_y * scale;
            render_char_scaled(canvas, draw_x, draw_y, ch, &color, scale);
            // advance stays 0 for attaching marks
        } else {
            last_base_x = current_x;
            render_char_scaled(canvas, current_x, current_y, ch, &color, scale);
            current_x += advance;
        }
    }
}

pub fn draw_text_centered(canvas: &mut ChitraCanvas, y: i64, text: &str, color: ChitraColor, scale: i64) {
    let (text_width, _) = measure_text(text);
    let x = (canvas.width - text_width * scale) / 2;
    draw_text(canvas, x, y, text, color, scale);
}

// ── effects.py ───────────────────────────────────────────────────────────────

pub mod effects {
    use super::{ChitraCanvas, ChitraColor};

    pub fn gradient_fill(
        canvas: &mut ChitraCanvas,
        x1: i64,
        y1: i64,
        x2: i64,
        y2: i64,
        color1: ChitraColor,
        color2: ChitraColor,
    ) {
        let mut height = y2 - y1;
        if height <= 0 {
            height = 1;
        }
        let mut y = y1;
        while y < y2 {
            let t = ((y - y1) as f64 / height as f64).clamp(0.0, 1.0);
            let r = (color1.r as f64 * (1.0 - t) + color2.r as f64 * t) as i64;
            let g = (color1.g as f64 * (1.0 - t) + color2.g as f64 * t) as i64;
            let b = (color1.b as f64 * (1.0 - t) + color2.b as f64 * t) as i64;
            // Python builds `ChitraColor(r, g, b)` — alpha defaults to 255.
            let gradient_color = ChitraColor { r, g, b, a: 255 };
            draw_horizontal_line(canvas, x1, y, x2, gradient_color);
            y += 1;
        }
    }

    pub fn radial_gradient(
        canvas: &mut ChitraCanvas,
        center_x: i64,
        center_y: i64,
        radius: i64,
        inner_color: ChitraColor,
        outer_color: ChitraColor,
    ) {
        let mut y = center_y - radius;
        while y <= center_y + radius {
            let mut x = center_x - radius;
            while x <= center_x + radius {
                let dx = (x - center_x) as f64;
                let dy = (y - center_y) as f64;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist <= radius as f64 {
                    let t = dist / radius as f64;
                    let r = (inner_color.r as f64 * (1.0 - t) + outer_color.r as f64 * t) as i64;
                    let g = (inner_color.g as f64 * (1.0 - t) + outer_color.g as f64 * t) as i64;
                    let b = (inner_color.b as f64 * (1.0 - t) + outer_color.b as f64 * t) as i64;
                    if let Ok(color) = ChitraColor::new(r, g, b) {
                        canvas.set_pixel(x, y, color);
                    }
                }
                x += 1;
            }
            y += 1;
        }
    }

    pub fn rotate(canvas: &ChitraCanvas, angle_deg: f64, center_x: i64, center_y: i64) -> ChitraCanvas {
        let mut rotated =
            ChitraCanvas::new(canvas.width, canvas.height, Some(canvas.background.clone())).expect("same dimensions");
        let angle_rad = angle_deg.to_radians();
        let cos_a = angle_rad.cos();
        let sin_a = angle_rad.sin();

        let mut y = 0;
        while y < canvas.height {
            let mut x = 0;
            while x < canvas.width {
                let dx = (x - center_x) as f64;
                let dy = (y - center_y) as f64;
                // Python: `int(dx * cos_a - dy * sin_a + center_x)` — the
                // center offset sits INSIDE the int() truncation here
                // (kaleidoscope puts it outside; keep both faithful).
                let rx = (dx * cos_a - dy * sin_a + center_x as f64) as i64;
                let ry = (dx * sin_a + dy * cos_a + center_y as f64) as i64;
                if rx >= 0 && rx < canvas.width && ry >= 0 && ry < canvas.height {
                    let color = canvas.get_pixel(x, y).expect("in bounds");
                    rotated.set_pixel(rx, ry, color);
                }
                x += 1;
            }
            y += 1;
        }
        rotated
    }

    pub fn mandala_pattern(
        canvas: &mut ChitraCanvas,
        center_x: i64,
        center_y: i64,
        radius: i64,
        petals: i64,
        colors: &[ChitraColor],
    ) {
        let colors: Vec<ChitraColor> = if colors.is_empty() {
            vec![ChitraColor { r: 255, g: 255, b: 255, a: 255 }]
        } else {
            colors.to_vec()
        };
        let angle_step = 360.0 / petals as f64;

        for i in 0..petals {
            let angle = i as f64 * angle_step;
            let color = colors[(i as usize) % colors.len()].clone();

            let start_x = (center_x as f64 + angle.to_radians().cos() * radius as f64 * 0.3) as i64;
            let start_y = (center_y as f64 + angle.to_radians().sin() * radius as f64 * 0.3) as i64;
            let end_x = (center_x as f64 + angle.to_radians().cos() * radius as f64) as i64;
            let end_y = (center_y as f64 + angle.to_radians().sin() * radius as f64) as i64;

            draw_line(canvas, start_x, start_y, end_x, end_y, color.clone());

            // Draw concentric circles (Python `range(radius//4, radius, radius//4)`).
            let step = radius / 4;
            if step > 0 {
                let mut r = step;
                while r < radius {
                    let circle_x = center_x as f64 + angle.to_radians().cos() * r as f64;
                    let circle_y = center_y as f64 + angle.to_radians().sin() * r as f64;
                    draw_circle(
                        canvas,
                        circle_x as i64,
                        circle_y as i64,
                        radius / 8,
                        color.clone(),
                    );
                    r += step;
                }
            }
        }
    }

    pub fn mirror_horizontal(canvas: &ChitraCanvas) -> ChitraCanvas {
        let mut mirrored =
            ChitraCanvas::new(canvas.width, canvas.height, Some(canvas.background.clone())).expect("same dimensions");
        for y in 0..canvas.height {
            for x in 0..canvas.width {
                let color = canvas.get_pixel(x, y).expect("in bounds");
                mirrored.set_pixel(canvas.width - 1 - x, y, color);
            }
        }
        mirrored
    }

    pub fn mirror_vertical(canvas: &ChitraCanvas) -> ChitraCanvas {
        let mut mirrored =
            ChitraCanvas::new(canvas.width, canvas.height, Some(canvas.background.clone())).expect("same dimensions");
        for y in 0..canvas.height {
            for x in 0..canvas.width {
                let color = canvas.get_pixel(x, y).expect("in bounds");
                mirrored.set_pixel(x, canvas.height - 1 - y, color);
            }
        }
        mirrored
    }

    pub fn kaleidoscope(canvas: &ChitraCanvas, segments: i64) -> ChitraCanvas {
        // Python: odd counts fall back to 8 segments.
        let segments = if segments % 2 != 0 { 8 } else { segments };
        let mut result =
            ChitraCanvas::new(canvas.width, canvas.height, Some(canvas.background.clone())).expect("same dimensions");
        let center_x = canvas.width / 2;
        let center_y = canvas.height / 2;
        let segment_angle = 360.0 / segments as f64;

        for y in 0..canvas.height {
            for x in 0..canvas.width {
                let color = canvas.get_pixel(x, y).expect("in bounds");
                for i in 0..segments {
                    let angle_rad = (i as f64 * segment_angle).to_radians();
                    let cos_a = angle_rad.cos();
                    let sin_a = angle_rad.sin();
                    let dx = (x - center_x) as f64;
                    let dy = (y - center_y) as f64;
                    let rx = (dx * cos_a - dy * sin_a) as i64 + center_x;
                    let ry = (dx * sin_a + dy * cos_a) as i64 + center_y;
                    if rx >= 0 && rx < canvas.width && ry >= 0 && ry < canvas.height {
                        result.set_pixel(rx, ry, color.clone());
                    }
                }
            }
        }
        result
    }

    pub fn draw_horizontal_line(canvas: &mut ChitraCanvas, x1: i64, y: i64, x2: i64, color: ChitraColor) {
        let mut x = x1;
        while x <= x2 {
            if x >= 0 && x < canvas.width && y >= 0 && y < canvas.height {
                canvas.set_pixel(x, y, color.clone());
            }
            x += 1;
        }
    }

    /// `ChitraEffects.draw_line` — Bresenham with explicit bounds checks.
    pub fn draw_line(canvas: &mut ChitraCanvas, mut x1: i64, mut y1: i64, x2: i64, y2: i64, color: ChitraColor) {
        let dx = (x2 - x1).abs();
        let dy = (y2 - y1).abs();
        let sx: i64 = if x1 < x2 { 1 } else { -1 };
        let sy: i64 = if y1 < y2 { 1 } else { -1 };
        let mut err = dx - dy;
        loop {
            if x1 >= 0 && x1 < canvas.width && y1 >= 0 && y1 < canvas.height {
                canvas.set_pixel(x1, y1, color.clone());
            }
            if x1 == x2 && y1 == y2 {
                break;
            }
            let e2 = 2 * err;
            if e2 > -dy {
                err -= dy;
                x1 += sx;
            }
            if e2 < dx {
                err += dx;
                y1 += sy;
            }
        }
    }

    /// `ChitraEffects.draw_circle` — the x=0/y=radius midpoint variant.
    pub fn draw_circle(canvas: &mut ChitraCanvas, center_x: i64, center_y: i64, radius: i64, color: ChitraColor) {
        let mut x: i64 = 0;
        let mut y = radius;
        let mut d = 3 - 2 * radius;
        while y >= x {
            let points = [
                (center_x + x, center_y + y),
                (center_x - x, center_y + y),
                (center_x + x, center_y - y),
                (center_x - x, center_y - y),
                (center_x + y, center_y + x),
                (center_x - y, center_y + x),
                (center_x + y, center_y - x),
                (center_x - y, center_y - x),
            ];
            for (px, py) in points {
                if px >= 0 && px < canvas.width && py >= 0 && py < canvas.height {
                    canvas.set_pixel(px, py, color.clone());
                }
            }
            x += 1;
            if d > 0 {
                y -= 1;
                d = d + 4 * (x - y) + 10;
            } else {
                d = d + 4 * x + 6;
            }
        }
    }

    pub fn fill_triangle(
        canvas: &mut ChitraCanvas,
        mut x1: i64,
        mut y1: i64,
        mut x2: i64,
        mut y2: i64,
        mut x3: i64,
        mut y3: i64,
        color: ChitraColor,
    ) {
        // Sort vertices by y-coordinate.
        let mut points = [(x1, y1), (x2, y2), (x3, y3)];
        points.sort_by_key(|p| p.1);
        (x1, y1) = points[0];
        (x2, y2) = points[1];
        (x3, y3) = points[2];

        let mut y = y1;
        while y <= y3 {
            let lx: i64;
            let rx: i64;
            if y < y2 {
                if y2 - y1 == 0 {
                    y += 1;
                    continue;
                }
                let t = (y - y1) as f64 / (y2 - y1) as f64;
                lx = (x1 as f64 + t * (x2 - x1) as f64) as i64;
                rx = (x1 as f64 + t * (x3 - x1) as f64) as i64;
            } else {
                if y3 - y2 == 0 {
                    y += 1;
                    continue;
                }
                let t = (y - y2) as f64 / (y3 - y2) as f64;
                lx = (x2 as f64 + t * (x3 - x2) as f64) as i64;
                rx = (x1 as f64 + ((y - y1) as f64 / (y3 - y1) as f64) * (x3 - x1) as f64) as i64;
            }
            let mut x = lx.min(rx);
            while x <= lx.max(rx) {
                if x >= 0 && x < canvas.width && y >= 0 && y < canvas.height {
                    canvas.set_pixel(x, y, color.clone());
                }
                x += 1;
            }
            y += 1;
        }
    }
}

// ── png_encoder.py ───────────────────────────────────────────────────────────

mod png {
    use super::{ChitraCanvas, ChitraColor};
    use crate::vm::VmError;

    const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

    fn crc32(data: &[u8]) -> u32 {
        // Standard PNG CRC-32 (IEEE 802.3 polynomial).
        static TABLE: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
        let table = TABLE.get_or_init(|| {
            let mut table = [0u32; 256];
            for (n, entry) in table.iter_mut().enumerate() {
                let mut c = n as u32;
                for _ in 0..8 {
                    if c & 1 != 0 {
                        c = 0xEDB88320 ^ (c >> 1);
                    } else {
                        c >>= 1;
                    }
                }
                *entry = c;
            }
            table
        });
        let mut crc: u32 = 0xFFFFFFFF;
        for &byte in data {
            crc = table[((crc ^ byte as u32) & 0xFF) as usize] ^ (crc >> 8);
        }
        crc ^ 0xFFFFFFFF
    }

    fn create_chunk(chunk_type: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut chunk = Vec::with_capacity(data.len() + 12);
        chunk.extend_from_slice(&(data.len() as u32).to_be_bytes());
        chunk.extend_from_slice(chunk_type);
        chunk.extend_from_slice(data);
        let mut crc_input = Vec::with_capacity(4 + data.len());
        crc_input.extend_from_slice(chunk_type);
        crc_input.extend_from_slice(data);
        chunk.extend_from_slice(&crc32(&crc_input).to_be_bytes());
        chunk
    }

    fn adler32(data: &[u8]) -> u32 {
        let mut a: u32 = 1;
        let mut b: u32 = 0;
        for &byte in data {
            a = (a + byte as u32) % 65521;
            b = (b + a) % 65521;
        }
        (b << 16) | a
    }

    /// zlib stream using DEFLATE stored (uncompressed) blocks — decodable by
    /// Python's `zlib.decompress` and by this module's inflate.
    fn zlib_compress_stored(data: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(data.len() + data.len() / 65535 * 5 + 16);
        // zlib header: CM=8, CINFO=7, FLEVEL=0, FDICT=0 → 0x78 0x01 (valid FCHECK).
        out.push(0x78);
        out.push(0x01);
        let mut offset = 0;
        loop {
            let remaining = data.len() - offset;
            let is_last = remaining <= 65535;
            let block_len = remaining.min(65535);
            out.push(if is_last { 1 } else { 0 }); // BFINAL + BTYPE=00, padding
            out.extend_from_slice(&(block_len as u16).to_le_bytes());
            out.extend_from_slice(&(!(block_len as u16)).to_le_bytes());
            out.extend_from_slice(&data[offset..offset + block_len]);
            offset += block_len;
            if is_last {
                break;
            }
        }
        out.extend_from_slice(&adler32(data).to_be_bytes());
        out
    }

    /// Full DEFLATE inflate (stored + fixed + dynamic Huffman), puff-style.
    fn inflate(data: &[u8]) -> Result<Vec<u8>, VmError> {
        struct BitReader<'a> {
            data: &'a [u8],
            pos: usize,
            bit: u32,
        }

        impl<'a> BitReader<'a> {
            fn read_bit(&mut self) -> Result<u32, VmError> {
                if self.pos >= self.data.len() {
                    return Err(VmError::Io(std::io::Error::new(
                        std::io::ErrorKind::UnexpectedEof,
                        "truncated deflate stream",
                    )));
                }
                let bit = ((self.data[self.pos] >> self.bit) & 1) as u32;
                self.bit += 1;
                if self.bit == 8 {
                    self.bit = 0;
                    self.pos += 1;
                }
                Ok(bit)
            }

            fn read_bits(&mut self, count: u32) -> Result<u32, VmError> {
                let mut value = 0;
                for i in 0..count {
                    value |= self.read_bit()? << i;
                }
                Ok(value)
            }

            fn align_byte(&mut self) {
                if self.bit != 0 {
                    self.bit = 0;
                    self.pos += 1;
                }
            }
        }

        // Canonical Huffman decoding table.
        struct Huffman {
            counts: [u16; 16],
            symbols: Vec<u16>,
        }

        impl Huffman {
            fn decode(&self, reader: &mut BitReader) -> Result<u16, VmError> {
                let mut code: i32 = 0;
                let mut first: i32 = 0;
                let mut index: i32 = 0;
                for len in 1..16 {
                    code |= reader.read_bit()? as i32;
                    let count = self.counts[len] as i32;
                    if code - count < first {
                        return Ok(self.symbols[(index + (code - first)) as usize]);
                    }
                    index += count;
                    first += count;
                    first <<= 1;
                    code <<= 1;
                }
                Err(VmError::Io(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "invalid huffman code in deflate stream",
                )))
            }
        }

        const LENGTH_BASE: [u16; 29] = [
            3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99,
            115, 131, 163, 195, 227, 258,
        ];
        const LENGTH_EXTRA: [u8; 29] = [
            0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
        ];
        const DIST_BASE: [u16; 30] = [
            1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025,
            1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
        ];
        const DIST_EXTRA: [u8; 30] = [
            0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12,
            12, 13, 13,
        ];

        fn fixed_tables() -> (Huffman, Huffman) {
            let mut lit_counts = [0u16; 16];
            let mut lit_symbols = Vec::with_capacity(288);
            for symbol in 0..=143u16 {
                lit_counts[8] += 1;
                lit_symbols.push(symbol);
            }
            for symbol in 144..=255u16 {
                lit_counts[9] += 1;
                lit_symbols.push(symbol);
            }
            for symbol in 256..=279u16 {
                lit_counts[7] += 1;
                lit_symbols.push(symbol);
            }
            for symbol in 280..=287u16 {
                lit_counts[8] += 1;
                lit_symbols.push(symbol);
            }
            // Canonical order requires sorting by (length, symbol).
            let mut ordered: Vec<(u16, u16)> =
                (0..288u16).map(|s| (if s < 144 { 8 } else if s < 256 { 9 } else if s < 280 { 7 } else { 8 }, s)).collect();
            ordered.sort();
            lit_symbols = ordered.iter().map(|(_, s)| *s).collect();

            let mut dist_counts = [0u16; 16];
            dist_counts[5] = 30;
            let dist_symbols: Vec<u16> = (0..30u16).collect();
            (Huffman { counts: lit_counts, symbols: lit_symbols }, Huffman { counts: dist_counts, symbols: dist_symbols })
        }

        fn dynamic_tables(reader: &mut BitReader) -> Result<(Huffman, Huffman), VmError> {
            const ORDER: [usize; 19] = [
                16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
            ];
            let hlit = reader.read_bits(5)? as usize + 257;
            let hdist = reader.read_bits(5)? as usize + 1;
            let hclen = reader.read_bits(4)? as usize + 4;

            let mut code_lengths = [0u8; 19];
            for &index in ORDER.iter().take(hclen) {
                code_lengths[index] = reader.read_bits(3)? as u8;
            }
            let code_table = build_table(&code_lengths)?;

            let mut lengths = vec![0u8; hlit + hdist];
            let mut i = 0;
            while i < hlit + hdist {
                let symbol = code_table.decode(reader)?;
                match symbol {
                    0..=15 => {
                        lengths[i] = symbol as u8;
                        i += 1;
                    }
                    16 => {
                        if i == 0 {
                            return Err(VmError::Io(std::io::Error::new(
                                std::io::ErrorKind::InvalidData,
                                "invalid repeat code",
                            )));
                        }
                        let previous = lengths[i - 1];
                        let repeat = 3 + reader.read_bits(2)? as usize;
                        for _ in 0..repeat {
                            if i >= lengths.len() {
                                break;
                            }
                            lengths[i] = previous;
                            i += 1;
                        }
                    }
                    17 => {
                        let repeat = 3 + reader.read_bits(3)? as usize;
                        i += repeat.min(lengths.len() - i);
                    }
                    18 => {
                        let repeat = 11 + reader.read_bits(7)? as usize;
                        i += repeat.min(lengths.len() - i);
                    }
                    _ => {
                        return Err(VmError::Io(std::io::Error::new(
                            std::io::ErrorKind::InvalidData,
                            "invalid code-length symbol",
                        )))
                    }
                }
            }
            let lit_table = build_table(&lengths[..hlit])?;
            let dist_table = build_table(&lengths[hlit..])?;
            Ok((lit_table, dist_table))
        }

        fn build_table(lengths: &[u8]) -> Result<Huffman, VmError> {
            let mut counts = [0u16; 16];
            for &len in lengths {
                if len > 0 {
                    counts[len as usize] += 1;
                }
            }
            // Over-subscribed code is invalid; incomplete codes are tolerated
            // for single-symbol trees.
            let mut left: i32 = 1;
            for len in 1..16 {
                left <<= 1;
                left -= counts[len] as i32;
                if left < 0 {
                    return Err(VmError::Io(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        "over-subscribed huffman code",
                    )));
                }
            }
            let offsets = [0usize; 16];
            let mut offsets = offsets;
            let mut total = 0usize;
            for len in 1..16 {
                offsets[len] = total;
                total += counts[len] as usize;
            }
            let mut symbols = vec![0u16; total];
            for (symbol, &len) in lengths.iter().enumerate() {
                if len > 0 {
                    symbols[offsets[len as usize]] = symbol as u16;
                    offsets[len as usize] += 1;
                }
            }
            Ok(Huffman { counts, symbols })
        }

        let mut reader = BitReader { data, pos: 0, bit: 0 };
        let mut out: Vec<u8> = Vec::new();
        loop {
            let bfinal = reader.read_bit()?;
            let btype = reader.read_bits(2)?;
            match btype {
                0 => {
                    reader.align_byte();
                    if reader.pos + 4 > reader.data.len() {
                        return Err(VmError::Io(std::io::Error::new(
                            std::io::ErrorKind::UnexpectedEof,
                            "truncated stored block",
                        )));
                    }
                    let len = u16::from_le_bytes([reader.data[reader.pos], reader.data[reader.pos + 1]]) as usize;
                    reader.pos += 4;
                    if reader.pos + len > reader.data.len() {
                        return Err(VmError::Io(std::io::Error::new(
                            std::io::ErrorKind::UnexpectedEof,
                            "truncated stored block data",
                        )));
                    }
                    out.extend_from_slice(&reader.data[reader.pos..reader.pos + len]);
                    reader.pos += len;
                }
                1 => {
                    let (lit_table, dist_table) = fixed_tables();
                    inflate_block(&mut reader, &lit_table, &dist_table, &mut out)?;
                }
                2 => {
                    let (lit_table, dist_table) = dynamic_tables(&mut reader)?;
                    inflate_block(&mut reader, &lit_table, &dist_table, &mut out)?;
                }
                _ => {
                    return Err(VmError::Io(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        "invalid deflate block type",
                    )))
                }
            }
            if bfinal == 1 {
                break;
            }
        }
        return Ok(out);

        fn inflate_block(
            reader: &mut BitReader,
            lit_table: &Huffman,
            dist_table: &Huffman,
            out: &mut Vec<u8>,
        ) -> Result<(), VmError> {
            loop {
                let symbol = lit_table.decode(reader)?;
                if symbol < 256 {
                    out.push(symbol as u8);
                } else if symbol == 256 {
                    return Ok(());
                } else {
                    let length_index = (symbol - 257) as usize;
                    if length_index >= LENGTH_BASE.len() {
                        return Err(VmError::Io(std::io::Error::new(
                            std::io::ErrorKind::InvalidData,
                            "invalid length symbol",
                        )));
                    }
                    let length = LENGTH_BASE[length_index] as usize
                        + reader.read_bits(LENGTH_EXTRA[length_index] as u32)? as usize;
                    let dist_symbol = dist_table.decode(reader)? as usize;
                    if dist_symbol >= DIST_BASE.len() {
                        return Err(VmError::Io(std::io::Error::new(
                            std::io::ErrorKind::InvalidData,
                            "invalid distance symbol",
                        )));
                    }
                    let distance = DIST_BASE[dist_symbol] as usize
                        + reader.read_bits(DIST_EXTRA[dist_symbol] as u32)? as usize;
                    if distance > out.len() {
                        return Err(VmError::Io(std::io::Error::new(
                            std::io::ErrorKind::InvalidData,
                            "deflate distance too far back",
                        )));
                    }
                    let start = out.len() - distance;
                    for offset in 0..length {
                        let byte = out[start + offset];
                        out.push(byte);
                    }
                }
            }
        }
    }

    pub fn save_png(canvas: &ChitraCanvas, filepath: &str) -> Result<(), VmError> {
        let width = canvas.width as u32;
        let height = canvas.height as u32;

        let mut ihdr_data = Vec::with_capacity(13);
        ihdr_data.extend_from_slice(&width.to_be_bytes());
        ihdr_data.extend_from_slice(&height.to_be_bytes());
        ihdr_data.extend_from_slice(&[8, 2, 0, 0, 0]); // depth 8, color type 2 (RGB)

        // Raw scanlines with filter byte 0 (None), matching the Python encoder.
        let mut raw_data = Vec::with_capacity((width as usize * height as usize) * 3 + height as usize);
        for y in 0..canvas.height {
            raw_data.push(0u8);
            for x in 0..canvas.width {
                let color = canvas
                    .get_pixel(x, y)
                    .map_err(|error| {
                        VmError::Io(std::io::Error::new(
                            std::io::ErrorKind::InvalidData,
                            error.to_string(),
                        ))
                    })?;
                raw_data.push(color.r.clamp(0, 255) as u8);
                raw_data.push(color.g.clamp(0, 255) as u8);
                raw_data.push(color.b.clamp(0, 255) as u8);
            }
        }
        let compressed = zlib_compress_stored(&raw_data);

        let mut file_bytes = Vec::with_capacity(compressed.len() + 100);
        file_bytes.extend_from_slice(&PNG_SIGNATURE);
        file_bytes.extend_from_slice(&create_chunk(b"IHDR", &ihdr_data));
        file_bytes.extend_from_slice(&create_chunk(b"IDAT", &compressed));
        file_bytes.extend_from_slice(&create_chunk(b"IEND", &[]));

        std::fs::write(filepath, &file_bytes).map_err(VmError::Io)
    }

    /// Mirrors the Python loader exactly, including its simplified filter
    /// handling (filter bytes are skipped without unfiltering).
    pub fn load_png(filepath: &str) -> Result<ChitraCanvas, VmError> {
        let data = std::fs::read(filepath).map_err(VmError::Io)?;
        if data.len() < 8 || data[..8] != PNG_SIGNATURE {
            return Err(VmError::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Not a valid PNG file",
            )));
        }

        let mut pos = 8usize;
        let mut width: u32 = 0;
        let mut height: u32 = 0;
        let mut image_data: Vec<u8> = Vec::new();
        while pos + 8 <= data.len() {
            let length = u32::from_be_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]) as usize;
            let chunk_type = &data[pos + 4..pos + 8];
            let chunk_data_start = pos + 8;
            let chunk_data_end = (pos + 8 + length).min(data.len());
            let chunk_data = &data[chunk_data_start..chunk_data_end];
            if chunk_type == b"IHDR" {
                if chunk_data.len() >= 8 {
                    width = u32::from_be_bytes([chunk_data[0], chunk_data[1], chunk_data[2], chunk_data[3]]);
                    height = u32::from_be_bytes([chunk_data[4], chunk_data[5], chunk_data[6], chunk_data[7]]);
                }
            } else if chunk_type == b"IDAT" {
                image_data.extend_from_slice(chunk_data);
            } else if chunk_type == b"IEND" {
                break;
            }
            pos += 12 + length;
        }

        let decompressed = {
            // Skip the 2-byte zlib header (CMF/FLG) before the deflate data;
            // verify the trailing Adler-32 like a real zlib consumer.
            if image_data.len() < 6 {
                return Err(VmError::Io(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "truncated zlib stream",
                )));
            }
            let (cmf, flg) = (image_data[0], image_data[1]);
            if (u16::from(cmf) * 256 + u16::from(flg)) % 31 != 0 || cmf & 0x0F != 8 {
                return Err(VmError::Io(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "invalid zlib header",
                )));
            }
            if image_data[1] & 0x20 != 0 {
                return Err(VmError::Io(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "zlib preset dictionary unsupported",
                )));
            }
            let raw = inflate(&image_data[2..])?;
            let expected = u32::from_be_bytes([
                image_data[image_data.len() - 4],
                image_data[image_data.len() - 3],
                image_data[image_data.len() - 2],
                image_data[image_data.len() - 1],
            ]);
            if adler32(&raw) != expected {
                return Err(VmError::Io(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "zlib adler32 mismatch",
                )));
            }
            raw
        };

        let mut canvas = ChitraCanvas::new(width as i64, height as i64, None)?;
        let mut pos = 0usize;
        for y in 0..height {
            if pos >= decompressed.len() {
                break;
            }
            // Filter byte is read and skipped (Python's simplified loader).
            let _filter_type = decompressed[pos];
            pos += 1;
            for x in 0..width {
                if pos + 3 > decompressed.len() {
                    return Err(VmError::Io(std::io::Error::new(
                        std::io::ErrorKind::UnexpectedEof,
                        "truncated PNG scanline",
                    )));
                }
                let r = decompressed[pos] as i64;
                let g = decompressed[pos + 1] as i64;
                let b = decompressed[pos + 2] as i64;
                pos += 3;
                let color = ChitraColor::new(r, g, b)?;
                canvas.set_pixel(x as i64, y as i64, color);
            }
        }
        Ok(canvas)
    }
}

pub use png::{load_png, save_png};

/// `_chitra_gradient` from the branch runtime (`runtime.py`): horizontal
/// interpolation across x, then every y for that x.
pub fn gradient_builtin(canvas: &mut ChitraCanvas, c1: ChitraColor, c2: ChitraColor) {
    let width = canvas.width;
    for x in 0..width {
        let ratio = x as f64 / 1.max(width - 1) as f64;
        let r = (c1.r as f64 * (1.0 - ratio) + c2.r as f64 * ratio) as i64;
        let g = (c1.g as f64 * (1.0 - ratio) + c2.g as f64 * ratio) as i64;
        let b = (c1.b as f64 * (1.0 - ratio) + c2.b as f64 * ratio) as i64;
        for y in 0..canvas.height {
            if let Ok(color) = ChitraColor::new(r, g, b) {
                canvas.set_pixel(x, y, color);
            }
        }
    }
}

// ── VM value adapters ────────────────────────────────────────────────────────

/// Shared canvas handle used by `Value::Canvas`.
pub type CanvasHandle = Rc<RefCell<ChitraCanvas>>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_lookup_matches_python_tables() {
        assert_eq!(get_color("श्वेत").unwrap(), ChitraColor::new(255, 255, 255).unwrap());
        assert_eq!(get_color("red").unwrap(), ChitraColor::new(255, 0, 0).unwrap());
        assert_eq!(get_color("RED").unwrap(), ChitraColor::new(255, 0, 0).unwrap());
        assert_eq!(get_color("#ff0000").unwrap(), ChitraColor::new(255, 0, 0).unwrap());
        assert!(get_color("not_a_color").is_err());
    }

    #[test]
    fn png_round_trip_matches_python_loader_semantics() {
        let mut canvas = ChitraCanvas::new(16, 16, None).unwrap();
        draw_line(&mut canvas, 0, 0, 15, 15, ChitraColor::new(255, 0, 0).unwrap());
        let dir = std::env::temp_dir().join("vakvm_chitra_test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("roundtrip.png");
        save_png(&canvas, path.to_str().unwrap()).unwrap();
        let loaded = load_png(path.to_str().unwrap()).unwrap();
        // Filter type 0 → pixels survive the round trip byte-identically.
        for y in 0..canvas.height {
            for x in 0..canvas.width {
                assert_eq!(
                    canvas.get_pixel(x, y).unwrap(),
                    loaded.get_pixel(x, y).unwrap(),
                    "pixel mismatch at ({x}, {y})"
                );
            }
        }
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn bresenham_line_matches_python_reference() {
        // Python reference (primitives.draw_line) for (0,0)→(4,2):
        // [(0, 0), (1, 0), (2, 1), (3, 1), (4, 2)].
        let mut canvas = ChitraCanvas::new(8, 8, None).unwrap();
        draw_line(&mut canvas, 0, 0, 4, 2, ChitraColor::new(0, 0, 0).unwrap());
        let on = |x: i64, y: i64| canvas.get_pixel(x, y).unwrap().r == 0;
        assert!(on(0, 0) && on(1, 0) && on(2, 1) && on(3, 1) && on(4, 2));
        // The Python algorithm plots exactly these five pixels.
        let black: Vec<(i64, i64)> = (0..8)
            .flat_map(|y| (0..8).map(move |x| (x, y)))
            .filter(|(x, y)| on(*x, *y))
            .collect();
        assert_eq!(black, vec![(0, 0), (1, 0), (2, 1), (3, 1), (4, 2)]);
    }
}
