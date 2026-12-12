//! Raw RFB geometry. Convert to byte offsets only within a single scanline.
use std::ops::Range;

pub struct Size {
    pub stride: usize,
    height: usize,
}
impl Size {
    pub fn new(width: usize, height: usize) -> Option<Self> {
        if !(1..=4096).contains(&width) || !(1..=2160).contains(&height) {
            return None;
        }
        Some(Self {
            stride: width * 4,
            height,
        })
    }

    pub fn bytes(&self) -> usize {
        self.stride * self.height
    }

    pub fn region(&self, rect: [usize; 4], budget: &mut usize) -> Option<Region> {
        let [x, y, w, h] = rect;
        if w == 0
            || h == 0
            || x.checked_add(w)? > self.stride / 4
            || y.checked_add(h)? > self.height
        {
            return None;
        }
        *budget = budget.checked_sub(w * h)?;
        Some(Region {
            first: y,
            rows: h,
            bytes: x * 4..(x + w) * 4,
        })
    }
}

pub struct Region {
    pub first: usize,
    pub rows: usize,
    pub bytes: Range<usize>,
}
