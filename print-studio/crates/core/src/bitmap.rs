use image::{GrayImage, Luma};

/// 1-bit image. `true` = black dot.
#[derive(Clone, Debug)]
pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    pub dots: Vec<bool>,
}

impl Bitmap {
    pub fn new(width: u32, height: u32) -> Self {
        Self { width, height, dots: vec![false; (width * height) as usize] }
    }
    #[inline]
    pub fn get(&self, x: u32, y: u32) -> bool { self.dots[(y * self.width + x) as usize] }
    #[inline]
    pub fn set(&mut self, x: u32, y: u32, v: bool) { let w = self.width; self.dots[(y * w + x) as usize] = v; }

    /// Shift horizontally by `dx` dots (positive = right), keeping the width.
    pub fn shifted(&self, dx: i32) -> Bitmap {
        if dx == 0 { return self.clone(); }
        let mut out = Bitmap::new(self.width, self.height);
        for y in 0..self.height {
            for x in 0..self.width {
                let sx = x as i32 - dx;
                if sx >= 0 && (sx as u32) < self.width && self.get(sx as u32, y) { out.set(x, y, true); }
            }
        }
        out
    }

    /// Paste `other` at (x, y).
    pub fn blit(&mut self, other: &Bitmap, x: i32, y: i32) {
        for oy in 0..other.height {
            for ox in 0..other.width {
                let (tx, ty) = (x + ox as i32, y + oy as i32);
                if tx >= 0 && ty >= 0 && (tx as u32) < self.width && (ty as u32) < self.height && other.get(ox, oy) {
                    self.set(tx as u32, ty as u32, true);
                }
            }
        }
    }

    /// Rows packed MSB-first, `ceil(width/8)` bytes per row (ESC/POS raster format).
    pub fn packed_rows(&self) -> Vec<Vec<u8>> {
        let bpr = self.width.div_ceil(8) as usize;
        (0..self.height).map(|y| {
            let mut row = vec![0u8; bpr];
            for x in 0..self.width {
                if self.get(x, y) { row[(x >> 3) as usize] |= 0x80 >> (x & 7); }
            }
            row
        }).collect()
    }

    pub fn to_gray(&self) -> GrayImage {
        GrayImage::from_fn(self.width, self.height.max(1), |x, y| {
            if y < self.height && self.get(x, y) { Luma([0]) } else { Luma([255]) }
        })
    }

    pub fn to_png(&self) -> anyhow::Result<Vec<u8>> {
        let mut out = std::io::Cursor::new(Vec::new());
        self.to_gray().write_to(&mut out, image::ImageFormat::Png)?;
        Ok(out.into_inner())
    }

    /// Trim fully white rows at the bottom.
    pub fn trim_bottom(&mut self) {
        let mut h = self.height;
        while h > 0 && (0..self.width).all(|x| !self.get(x, h - 1)) { h -= 1; }
        self.height = h;
        self.dots.truncate((self.width * h) as usize);
    }
}
