//! Artwork for the native companion. Downsample in premultiplied space on
//! the decoder thread. Only the pixels needed at the current DPI survive.
use crate::paint::Image;

pub type Frame = [u8; 8];

pub fn valid([a, b, _, _, keys, fx, _, _]: Frame) -> bool {
    a < 156 && b < 156 && keys < 25 && fx <= 80
}

#[inline]
fn pack(r: u32, g: u32, b: u32, a: u32) -> u32 {
    (a << 24) | ((r * a + 127) / 255 << 16) | ((g * a + 127) / 255 << 8) | (b * a + 127) / 255
}
#[inline]
fn weighted(a: u32, x: u32, b: u32, y: u32) -> u32 {
    let pair =
        |a: u32, b: u32| (((a & 0xff00ff) * x + (b & 0xff00ff) * y + 0x800080) >> 8) & 0xff00ff;
    pair(a, b) | (pair(a >> 8, b >> 8) << 8)
}
#[inline]
fn over(dst: &mut u32, src: u32) {
    match src >> 24 {
        0 => (),
        255 => *dst = src,
        alpha => *dst = weighted(src, 256, *dst, 256 - alpha - (alpha >> 7)),
    }
}

// Weight each contributing source pixel by its exact overlap with one
// destination pixel. Keep atlas cells independent, including transparent edges.
fn taps(src: usize, dst: usize) -> Vec<Vec<(usize, u32)>> {
    (0..dst)
        .map(|i| {
            if dst > src {
                let x =
                    ((i as f32 + 0.5) * src as f32 / dst as f32 - 0.5).clamp(0., (src - 1) as f32);
                let frac = (x.fract() * 256.).round() as u32;
                return vec![
                    (x as usize, 256 - frac),
                    ((x as usize + 1).min(src - 1), frac),
                ];
            }
            let start = i * src;
            let end = start + src;
            let mut last = 0;
            (start / dst..end.div_ceil(dst))
                .map(|j| {
                    let cumulative = ((((j + 1) * dst).min(end) - start) * 256 + src / 2) / src;
                    let weight = cumulative - last;
                    last = cumulative;
                    (j, weight as u32)
                })
                .collect()
        })
        .collect()
}

struct Tile {
    w: usize,
    h: usize,
    pixels: Vec<u32>,
}

struct Grid {
    xs: Vec<Vec<(usize, u32)>>,
    ys: Vec<Vec<(usize, u32)>>,
}
impl Grid {
    fn new(w: usize, h: usize, width: usize, height: usize) -> Self {
        Self {
            xs: taps(w, width),
            ys: taps(h, height),
        }
    }
    fn tile(&self, source: &Image, ox: usize, oy: usize) -> Tile {
        let w = self.xs.len();
        let h = self.ys.len();
        let mut pixels = Vec::with_capacity(w * h);
        for row in &self.ys {
            for col in &self.xs {
                let (mut r, mut g, mut b, mut a) = (0u32, 0u32, 0u32, 0u32);
                for &(v, wy) in row {
                    let start = ((oy + v) * source.width + ox) * source.stride;
                    for &(u, wx) in col {
                        let i = start + u * source.stride;
                        let alpha = if source.stride == 4 {
                            source.data[i + 3] as u32
                        } else {
                            255
                        };
                        if alpha == 0 {
                            continue;
                        }
                        let k = alpha * wx * wy;
                        a += k;
                        r += source.data[i] as u32 * k;
                        g += source.data[i + 1] as u32 * k;
                        b += source.data[i + 2] as u32 * k;
                    }
                }
                let c = |v: u32| (v + 255 * 32768) / (255 * 65536);
                pixels.push(((a + 32768) >> 16) << 24 | c(r) << 16 | c(g) << 8 | c(b));
            }
        }
        Tile { w, h, pixels }
    }
}

impl Tile {
    fn blit(
        &self,
        out: &mut [u32],
        size: usize,
        x: i32,
        y: i32,
        width: usize,
        height: usize,
        opacity: u32,
    ) {
        if width == 0 || height == 0 || opacity == 0 {
            return;
        }
        let left = (-x).max(0) as usize;
        let right = width.min((size as i32 - x).max(0) as usize);
        if left >= right {
            return;
        }
        for j in (-y).max(0) as usize..height.min((size as i32 - y).max(0) as usize) {
            let start = ((j as i32 + y) as usize) * size;
            let src = j * self.h / height * self.w;
            for i in left..right {
                let p = self.pixels[src + i * self.w / width];
                let pixel = if opacity == 256 {
                    p
                } else {
                    weighted(p, opacity, 0, 0)
                };
                over(&mut out[start + (i as i32 + x) as usize], pixel)
            }
        }
    }
}

pub struct Label(Tile);
impl Label {
    pub fn new(width: usize, data: Vec<u8>) -> Option<Self> {
        if width == 0
            || width > 1024
            || data.is_empty()
            || data.len() % (4 * width) != 0
            || data.len() > 4 * width * 128
        {
            return None;
        }
        let pixels = data
            .chunks_exact(4)
            .map(|p| pack(p[0] as _, p[1] as _, p[2] as _, p[3] as _))
            .collect();
        Some(Self(Tile {
            w: width,
            h: data.len() / 4 / width,
            pixels,
        }))
    }
    pub fn draw(&self, out: &mut [u32], size: usize) {
        self.0.blit(
            out,
            size,
            0,
            0,
            size,
            (self.0.h * size / self.0.w).max(1),
            256,
        )
    }
}

pub struct Art {
    pub size: usize,
    body: Vec<Tile>,
    keys: Vec<Tile>,
    fx: Vec<Tile>,
}
impl Art {
    pub fn load(
        size: usize,
        name: &str,
        mut read: impl FnMut(&str) -> Option<Image>,
    ) -> Option<Self> {
        if !(16..=768).contains(&size) {
            return None;
        }
        let px = |n: usize| ((n * size + 226) / 453).max(1);
        let mut body = Vec::with_capacity(156);
        for (key, cols, rows) in [(name.to_string(), 12, 11), (format!("{name}-extra"), 8, 3)] {
            let image = read(&key)?;
            let cell = image.width / cols;
            if cell == 0 || image.height != rows * cell || image.width != cols * cell {
                return None;
            }
            let grid = Grid::new(cell, cell, px(320), px(320));
            for y in 0..rows {
                for x in 0..cols {
                    body.push(grid.tile(&image, x * cell, y * cell));
                }
            }
        }
        let props = read("companion-props")?;
        if props.width != 1440 || props.height != 2432 {
            return None;
        }
        let tiles = |count, cols, width, height, top| {
            let grid = Grid::new(width, height, px(width), px(height));
            (0..count)
                .map(|i: usize| grid.tile(&props, i % cols * width, top + i / cols * height))
                .collect::<Vec<_>>()
        };
        let keys = tiles(50, 5, 288, 80, 0);
        let mut fx = tiles(57, 12, 112, 168, 800);
        fx.extend(tiles(23, 4, 360, 132, 1640));
        Some(Self {
            size,
            body,
            keys,
            fx,
        })
    }

    pub fn draw(&self, out: &mut [u32], frame: Frame, drop: f32) {
        let [left, right, q, keys, pressure, cue, foot_l, foot_r] = frame;
        let size = self.size;
        let scale = size as f32 / 453.;
        let pos = |v: f32| ((70. + v) * scale).round() as i32;
        let offset = (size as f32 * drop).round() as i32;
        let lift = keys as f32 / 255.;
        out.fill(0);
        if drop >= 0.89 {
            return;
        }
        let shadow = |out: &mut [u32], cx: f32, cy: f32, rx: f32, ry: f32, strength: u8| {
            if strength == 0 {
                return;
            }
            let x = (70. + cx) * scale;
            let y = (70. + cy) * scale + offset as f32;
            let (rx, ry) = (rx * scale, ry * scale);
            for row in ((y - ry).floor().max(0.) as usize)..((y + ry).ceil() as usize).min(size) {
                let yy = ((row as f32 + 0.5 - y) / ry).powi(2);
                for col in ((x - rx).floor().max(0.) as usize)..((x + rx).ceil() as usize).min(size)
                {
                    let d = (((col as f32 + 0.5 - x) / rx).powi(2) + yy).sqrt();
                    if d < 1. {
                        over(
                            &mut out[row * size + col],
                            pack(0, 6, 15, (strength as f32 * (1. - d)) as u32),
                        )
                    }
                }
            }
        };
        shadow(out, 164., 299., 135., 10., 168);
        shadow(out, 139., 301., 43., 9., foot_l);
        shadow(out, 206., 301., 44., 9., foot_r);
        let board = |out: &mut [u32], front: usize| {
            if keys == 0 {
                return;
            }
            let tile = &self.keys[front + pressure as usize];
            let w = (tile.w as f32 * (0.78 + 0.22 * lift)).round() as usize;
            let h = (tile.h as f32 * lift).round() as usize;
            let x = pos(165.) - w as i32 / 2;
            let y = pos(298. - 60. * lift) + offset;
            tile.blit(out, size, x, y, w, h, keys as u32 + (keys as u32 >> 7))
        };
        board(out, 0);
        let a = &self.body[left as usize];
        let b = &self.body[right as usize];
        let x = pos(-4.) as usize;
        let y = pos(-4. - 28. * lift) + offset;
        let weight = q as u32 + (q as u32 >> 7);
        for v in 0..a.h {
            let row = y + v as i32;
            if row < 0 || row >= size as i32 {
                continue;
            }
            let start = row as usize * size + x;
            let row = &mut out[start..start + a.w];
            let k = v * a.w;
            for (i, dst) in row.iter_mut().enumerate() {
                let p = a.pixels[k + i];
                let src = if weight == 0 {
                    p
                } else {
                    weighted(p, 256 - weight, b.pixels[k + i], weight)
                };
                over(dst, src)
            }
        }
        board(out, 25);
        if cue > 0 {
            let tile = &self.fx[cue as usize - 1];
            let (x, y) = if cue <= 57 { (-52., -20.) } else { (0., 48.) };
            tile.blit(out, size, pos(x), pos(y) + offset, tile.w, tile.h, 256)
        }
        // The paws rest at the input edge. Keep the rest of the desktop
        // click-through while the character disappears behind that edge.
        out[(size * 83 + 50) / 100 * size..].fill(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filtering_keeps_alpha_and_ignores_rgb_under_transparency() {
        for size in [16, 87, 119, 223, 224, 302, 320, 404] {
            for row in taps(224, size) {
                assert_eq!(row.iter().map(|p| p.1).sum::<u32>(), 256);
                assert!(row.iter().all(|p| p.0 < 224))
            }
        }
        let source = Image {
            width: 2,
            height: 1,
            stride: 4,
            data: vec![255, 0, 0, 255, 0, 255, 0, 0],
        };
        assert_eq!(
            Grid::new(2, 1, 1, 1).tile(&source, 0, 0).pixels,
            [0x80800000]
        );
        let mut blue = 0xff0000ff;
        over(&mut blue, 0x80800000);
        assert_eq!(blue, 0xff80007f);
        assert!(!valid([156, 0, 0, 0, 0, 0, 0, 0]));
        assert!(!valid([0, 0, 0, 0, 25, 0, 0, 0]));
        assert!(Label::new(123, vec![0; 3]).is_none());
    }
    #[test]
    fn real_companion_art_is_visible_and_the_dive_clears_it() {
        for (name, size) in [("fox", 123), ("doudou", 210), ("frog", 98), ("panda", 168)] {
            let art = Art::load(size, name, |id| {
                let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../public")
                    .join(format!("{id}.webp"));
                Image::decode(&std::fs::read(file).ok()?)
            })
            .unwrap();
            let mut surface = vec![0; size * size];
            for pose in [
                [96, 96, 0, 0, 0, 0, 199, 194],
                [40, 41, 128, 255, 24, 0, 0, 0],
                [139, 139, 0, 0, 0, 0, 64, 124],
                [0, 1, 0, 0, 0, 18, 0, 0],
                [128, 128, 0, 0, 0, 72, 0, 0],
            ] {
                art.draw(&mut surface, pose, 0.);
                assert!(surface.iter().filter(|p| **p >> 24 > 128).count() > size * size / 10);
                for p in &surface {
                    let a = p >> 24;
                    assert!((p & 255) <= a && ((p >> 8) & 255) <= a && ((p >> 16) & 255) <= a)
                }
                assert!(surface[size * size * 85 / 100..].iter().all(|p| *p == 0));
                art.draw(&mut surface, pose, 0.9);
                assert!(surface.iter().all(|p| *p == 0))
            }
        }
    }
}
