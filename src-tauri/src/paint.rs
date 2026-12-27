//! CPU-side premultiplied BGRA for Windows layered windows. The wallpaper
//! stays in the DIB. Save and restore just the pixels touched by a particle;
//! no full-screen clear, extra full-size copy, or WebView compositor.
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    Sakura,
    Rain,
    Stars,
    Snow,
    Forest,
    Aurora,
}
impl Scene {
    pub fn named(s: &str) -> Self {
        match s {
            "sakura" => Self::Sakura,
            "rain" => Self::Rain,
            "stars" => Self::Stars,
            "snow" => Self::Snow,
            "forest" => Self::Forest,
            _ => Self::Aurora,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Sakura => "sakura",
            Self::Rain => "rain",
            Self::Stars => "stars",
            Self::Snow => "snow",
            Self::Forest => "forest",
            Self::Aurora => "aurora",
        }
    }
    pub fn fps(self) -> u32 {
        if self == Self::Rain {
            30
        } else {
            20
        }
    }
}

pub struct Image {
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) data: Vec<u8>,
    pub(crate) stride: usize,
}
impl Image {
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let mut decoder = image_webp::WebPDecoder::new(std::io::Cursor::new(bytes)).ok()?;
        let (width, height) = decoder.dimensions();
        let stride = if decoder.has_alpha() { 4 } else { 3 };
        let size = decoder.output_buffer_size()?;
        if size > 80 * 1024 * 1024 || width == 0 || height == 0 {
            return None;
        }
        let mut data = vec![0; size];
        decoder.read_image(&mut data).ok()?;
        Some(Self {
            width: width as usize,
            height: height as usize,
            data,
            stride,
        })
    }

    // Same centered "cover" and 14%/15% fade as the original scene. Evaluate
    // the texture transform once per resize and share the decode across clients.
    pub fn cover(&self, out: &mut [u32], w: usize, h: usize) {
        let step = (self.width as f64 / w as f64).min(self.height as f64 / h as f64);
        let axis = |pos: usize, span: usize, src: usize| {
            let f = ((pos as f64 + 0.5 - span as f64 / 2.) * step + src as f64 / 2. - 0.5)
                .clamp(0., (src - 1) as f64);
            (f as usize, ((f.fract() * 256.).round() as u32).min(256))
        };
        let columns: Vec<_> = (0..w)
            .map(|x| {
                let (u, t) = axis(x, w, self.width);
                (
                    u * self.stride,
                    (u + 1).min(self.width - 1) * self.stride,
                    t,
                )
            })
            .collect();
        for (y, row) in out.chunks_exact_mut(w).enumerate() {
            let (v, q) = axis(y, h, self.height);
            let first = &self.data[v * self.width * self.stride..];
            let next = &self.data[(v + 1).min(self.height - 1) * self.width * self.stride..];
            let alpha = (255. * 0.17 * mask((y as f32 + 0.5) / h as f32)).round() as u32;
            for (dst, &(left, right, t)) in row.iter_mut().zip(&columns) {
                let component = |i: usize| {
                    let a = first[left + i] as u32 * (256 - t) + first[right + i] as u32 * t;
                    let b = next[left + i] as u32 * (256 - t) + next[right + i] as u32 * t;
                    (((a * (256 - q) + b * q + 32768) >> 16) * alpha + 127) / 255
                };
                *dst = alpha << 24 | component(0) << 16 | component(1) << 8 | component(2);
            }
        }
    }
}

fn mask(y: f32) -> f32 {
    (y / 0.14).min((1. - y) / 0.15).clamp(0., 1.)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Region {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}
impl Region {
    pub fn merge(a: Option<Self>, b: Option<Self>) -> Option<Self> {
        match (a, b) {
            (Some(p), Some(q)) => Some(Self {
                left: p.left.min(q.left),
                top: p.top.min(q.top),
                right: p.right.max(q.right),
                bottom: p.bottom.max(q.bottom),
            }),
            _ => a.or(b),
        }
    }
}

#[derive(Default)]
pub struct Damage {
    saved: Vec<(u32, u32)>,
    pub boxes: [Option<Region>; 2],
}
impl Damage {
    pub fn restore(&mut self, pixels: &mut [u32]) -> [Option<Region>; 2] {
        // Reverse order matters where a bright star overlaps its halo.
        for (i, old) in self.saved.drain(..).rev() {
            pixels[i as usize] = old
        }
        std::mem::take(&mut self.boxes)
    }
}

pub struct Canvas<'a> {
    pub pixels: &'a mut [u32],
    pub width: i32,
    pub height: i32,
    pub damage: &'a mut Damage,
}

fn over(bg: u32, ink: u32, a: u32) -> u32 {
    let component = |shift: u32| {
        (((ink >> shift & 255) * a + (bg >> shift & 255) * (255 - a) + 127) / 255) << shift
    };
    let alpha = a + ((bg >> 24) * (255 - a) + 127) / 255;
    (alpha << 24) | component(16) | component(8) | component(0)
}
impl Canvas<'_> {
    // Clip the tiny sprite footprint to the surface. Only actually changed
    // pixels enter the undo log. Input coordinates may be right at an edge.
    fn sprite(
        &mut self,
        x: f32,
        y: f32,
        r: f32,
        ink: u32,
        alpha: f32,
        coverage: impl Fn(f32, f32) -> f32,
    ) {
        if alpha <= 0.001 || r < 0.1 {
            return;
        }
        let rect = Region {
            left: ((x - r).floor() as i32).max(0),
            right: ((x + r).ceil() as i32).min(self.width),
            top: ((y - r).floor() as i32).max(0),
            bottom: ((y + r).ceil() as i32).min(self.height),
        };
        if rect.left >= rect.right || rect.top >= rect.bottom {
            return;
        }
        let slot = usize::from(x > self.width as f32 * 0.5);
        self.damage.boxes[slot] = Region::merge(self.damage.boxes[slot], Some(rect));
        for py in rect.top..rect.bottom {
            for px in rect.left..rect.right {
                let opacity = coverage(px as f32 + 0.5 - x, py as f32 + 0.5 - y) * alpha;
                let a = (opacity.clamp(0., 1.) * 255. + 0.5) as u32;
                if a == 0 {
                    continue;
                }
                let i = (py * self.width + px) as usize;
                let old = self.pixels[i];
                let new = over(old, ink, a);
                if old != new {
                    self.damage.saved.push((i as u32, old));
                    self.pixels[i] = new;
                }
            }
        }
    }
    fn dot(&mut self, x: f32, y: f32, r: f32, color: u32, alpha: f32) {
        self.sprite(x, y, r + 1., color, alpha, |u, v| {
            r + 0.5 - (u * u + v * v).sqrt()
        })
    }
    fn sparkle(&mut self, x: f32, y: f32, r: f32, angle: f32, color: u32, a: f32) {
        if r < 0.1 {
            return;
        }
        let (sin, cos) = angle.sin_cos();
        self.sprite(x, y, r + 1., color, a, |u, v| {
            let p = (u * cos + v * sin).abs();
            let q = (v * cos - u * sin).abs();
            r - p - q - 1.32 * (p * q).sqrt() + 0.5
        })
    }
    pub fn particles(&mut self, scene: Scene, time: f32, dpr: f32) {
        use Scene::*;
        let w = self.width as f32 / dpr;
        let h = self.height as f32 / dpr;
        let density = (w * h / 970000.).sqrt().min(1.);
        let count = match scene {
            Sakura => 34,
            Rain => 86,
            Stars => 42,
            Snow => 58,
            Forest => 28,
            Aurora => 26,
        };
        let scale = (w / 920.).min(h / 640.).min(1.25);
        let margin = (w * 0.23).min(280.);
        let speed = match scene {
            Rain => 215.,
            Snow => 23.,
            _ => 31.,
        };
        for i in 0..(count as f32 * density).ceil() as usize {
            let n = (i + 1) as f32;
            let lane = (n * 0.618034).fract();
            let phase = TAU * (n * 0.41421357).fract();
            let start = (n * 0.7548777).fract();
            let depth = (n * 0.32471797).fract();
            let wave = time * (0.5 + depth * 0.34) + phase;
            let drift = if scene == Rain { 0.006 } else { 0.052 };
            let offset = margin * (0.09 + lane * 0.83 + drift * wave.sin());
            let x = if i % 2 == 0 { offset } else { w - offset } * dpr;
            let t = if matches!(scene, Sakura | Rain | Snow) {
                (start + time * speed * (0.55 + depth) * scale / h).fract()
            } else {
                start * 0.9 + 0.05 + 0.022 * wave.sin()
            };
            let y = t * h * dpr;
            let fade = (t * 12.).min((1. - t) * 12.).min(1.);
            let a = 0.17 * mask(t) * fade * (1. - lane * lane) * (0.46 + depth * 0.32);
            let size = scale * (0.64 + depth * 0.68) * dpr;
            let twinkle = a * (0.57 + (wave * 1.55).sin() * 0.4);
            match scene {
                Rain => {
                    self.sprite(
                        x - size,
                        y + 6.5 * size,
                        7.5 * size + 1.,
                        0xffffff,
                        a * 0.55,
                        |u, v| {
                            let f = ((-2. * u + 13. * v) / 173.).clamp(-0.5 * size, 0.5 * size);
                            0.5 * size + 0.5 - ((u + 2. * f).powi(2) + (v - 13. * f).powi(2)).sqrt()
                        },
                    );
                }
                Sakura => {
                    let (sin, cos) = (wave * 0.6 + wave.sin() * 0.5).sin_cos();
                    let r = size * 5.6;
                    let squeeze = 0.52 + 0.36 * wave.cos();
                    self.sprite(x, y, r + 1., 0xffd7e3, a, |u, v| {
                        let p = u * cos + v * sin;
                        let q = (v * cos - u * sin) / squeeze;
                        let notch = (p - r * 0.68 - q.abs() * 1.6).max(0.);
                        r - (p * p + q * q).sqrt() - notch * 2. + 0.5
                    })
                }
                Snow => self.dot(x, y, 1.9 * size, 0xf4faff, a),
                Forest | Aurora => {
                    let color = if scene == Forest { 0xffee90 } else { 0x79ffda };
                    self.dot(x, y, size * 6., color, twinkle * 0.19);
                    self.dot(x, y, size * 3.1, color, twinkle * 0.19);
                    self.dot(
                        x,
                        y,
                        size * 1.4,
                        if scene == Forest { 0xfff8b8 } else { 0xcbfff6 },
                        twinkle,
                    );
                }
                Stars => {
                    self.dot(x, y, size * 1.25, 0xf3edff, twinkle);
                    if i % 4 == 0 {
                        self.sparkle(x, y, size * 4., 0., 0xf6edff, twinkle * 0.53)
                    }
                }
            }
        }
    }
    pub fn caret(&mut self, x: f32, y: f32, side: f32, elapsed: f32, dpr: f32) {
        let t = elapsed / 0.440;
        if !(0.0..1.0).contains(&t) {
            return;
        }
        let tint = if side > 0. { 0x9aeaff } else { 0xffd793 };
        if t < 0.55 {
            let r = (7. + 15. * t) * dpr;
            let a = 0.42 * (1. - t / 0.55).powi(2);
            self.sprite(x, y, r, tint, a, |u, v| {
                (1. - (u * u + v * v).sqrt() / r) / 0.55
            });
            self.sprite(x, y, r * 0.45, 0xfffdea, a, |u, v| {
                1. - (u * u + v * v).sqrt() / (r * 0.45)
            })
        }
        for i in 0..3 {
            let delay = i as f32 * 0.08;
            let p = ((t - delay) / (1. - delay)).max(0.);
            let rise = 1. - (1. - p).powi(2);
            let f = (PI * p).sin().max(0.);
            let a = f.powf(0.7);
            let r = [4.4, 3.1, 2.3][i] * f.powf(0.55) * dpr;
            let u = x + side * [1., -1., 1.][i] * (3. + rise * [11., 11., 21.][i]) * dpr;
            let v = y - (5. + rise * [33., 21., 15.][i]) * dpr;
            let color = if i == 1 { 0xe0b6ff } else { tint };
            let halo = r + 4.5 * dpr;
            self.sprite(u, v, halo, color, 0.36 * a, |a, b| {
                (1. - (a * a + b * b).sqrt() / halo).max(0.).powi(2)
            });
            self.sparkle(u, v, r, (p - 0.5) * side * 0.85, color, a);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn valid(p: u32) -> bool {
        let alpha = p >> 24;
        [p & 255, p >> 8 & 255, p >> 16 & 255]
            .into_iter()
            .all(|channel| channel <= alpha)
    }
    #[test]
    fn all_scenes_fade_and_animate_both_edges_without_ghosts() {
        let (w, h) = (1060, 680);
        for name in ["sakura", "rain", "stars", "snow", "forest", "aurora"] {
            let scene = Scene::named(name);
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(format!("../public/scn-{name}.webp"));
            let image = Image::decode(&std::fs::read(path).unwrap()).unwrap();
            let mut pixels = vec![0; w * h];
            image.cover(&mut pixels, w, h);
            assert!(pixels.iter().all(|&p| valid(p)));
            assert_eq!(pixels[w * h / 2] >> 24, 43);
            assert_eq!(pixels[0] >> 24, 0);
            assert_eq!(pixels[w * h - 1] >> 24, 0);
            let original = pixels.clone();
            let mut damage = Damage::default();
            for time in [0.1, 1.2, 12.5] {
                Canvas {
                    pixels: &mut pixels,
                    width: w as _,
                    height: h as _,
                    damage: &mut damage,
                }
                .particles(scene, time, 1.25);
                assert!(damage.boxes[0].unwrap().right < (w / 3) as i32);
                assert!(damage.boxes[1].unwrap().left > (2 * w / 3) as i32);
                for side in [false, true] {
                    assert!(damage
                        .saved
                        .iter()
                        .any(|&(i, _)| (i as usize % w > w / 2) == side));
                }
                assert!(damage.saved.iter().all(|&(i, _)| valid(pixels[i as usize])));
                assert!(damage.saved.len() < w * h / 10);
                damage.restore(&mut pixels);
                assert_eq!(pixels, original);
            }
        }
    }
    #[test]
    fn stars_are_local_clipped_and_expire() {
        let mut pixels = vec![0; 840 * 270];
        let mut damage = Damage::default();
        for (x, y) in [(210., 121.), (630., 216.), (0., 2.), (839., 269.)] {
            for age in [0., 0.15, 0.32, 0.44] {
                Canvas {
                    pixels: &mut pixels,
                    width: 840,
                    height: 270,
                    damage: &mut damage,
                }
                .caret(x, y, 1., age, 1.5);
                // At 150ms the radial glow still touches the insertion point.
                // By 320ms only the rising stars remain, offscreen at the top.
                assert_eq!(damage.saved.is_empty(), age >= 0.44 || (age >= 0.32 && y < 3.));
                for &(i, _) in &damage.saved {
                    let dx = (i % 840) as f32 - x;
                    let dy = (i / 840) as f32 - y;
                    assert!(dx.abs() < 60. && dy.abs() < 80. && valid(pixels[i as usize]));
                }
                damage.restore(&mut pixels);
                assert!(pixels.iter().all(|&p| p == 0));
            }
        }
    }
}
