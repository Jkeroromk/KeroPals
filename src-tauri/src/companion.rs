//! Native companion player. The settings webview supplies a motion plan
//! when the mood changes. No frame callbacks cross the webview boundary.
use super::{Command, Sender, Surface};
use crate::{
    events,
    paint::Image,
    sprite::{self, Art, Frame, Label},
};
use std::{
    sync::mpsc,
    time::{Duration, Instant},
};
use tauri::Manager;
use windows::Win32::{
    Foundation::{HWND, POINT, RECT},
    UI::WindowsAndMessaging::*,
};

#[link(name = "user32")]
extern "system" {
    fn SetCapture(h: HWND) -> HWND;
    fn ReleaseCapture() -> i32;
}
type Key = (&'static str, usize);

pub(super) enum Message {
    Select(&'static str, bool),
    Play(Vec<Frame>, usize),
    Label(Label),
    Dive(bool),
    Ready(Key, Option<Art>),
}

impl Sender {
    pub fn companion(&self, name: &str, locked: bool) {
        let pet = match name {
            "fox" => "fox",
            "panda" => "panda",
            "frog" => "frog",
            _ => "doudou",
        };
        self.send(Command::Pal(Message::Select(pet, locked)))
    }
    pub fn play(&self, frames: Vec<Frame>, loop_at: usize) {
        if loop_at < frames.len()
            && frames.len() <= 2400
            && frames.iter().copied().all(sprite::valid)
        {
            self.send(Command::Pal(Message::Play(frames, loop_at)))
        }
    }
    pub fn feedback(&self, width: usize, rgba: Vec<u8>) {
        if let Some(label) = Label::new(width, rgba) {
            self.send(Command::Pal(Message::Label(label)))
        }
    }
    pub fn dive(&self, hide: bool) {
        self.send(Command::Pal(Message::Dive(hide)))
    }
}

struct Plan {
    frames: Vec<Frame>,
    loop_at: usize,
    start: Instant,
}
impl Plan {
    fn sample(&self, now: Instant) -> (Frame, Option<Instant>) {
        let elapsed = now.saturating_duration_since(self.start).as_nanos();
        let frame = (elapsed * 60 / 1_000_000_000) as usize;
        let at = |i: usize| {
            self.frames[if i < self.frames.len() {
                i
            } else {
                self.loop_at + (i - self.loop_at) % (self.frames.len() - self.loop_at)
            }]
        };
        let value = at(frame);
        // A held exposure is a single presentation followed by a timed wait.
        let next = (frame + 1..=frame + self.frames.len())
            .find(|i| at(*i) != value)
            .map(|i| self.start + Duration::from_nanos((i as u64 * 1_000_000_000).div_ceil(60)));
        (value, next)
    }
}

struct Dive {
    start: Instant,
    from: f32,
    hide: bool,
}
impl Dive {
    // Same cubic Bezier timing as the original 215 ms dive / 400 ms peek.
    fn sample(&self, now: Instant) -> (f32, bool) {
        let (ms, x1, y1, x2, y2, target) = if self.hide {
            (215., 0.5, 0., 0.78, 0.4, 0.9)
        } else {
            (400., 0.2, 0.85, 0.32, 1.12, 0.)
        };
        let t = now.saturating_duration_since(self.start).as_secs_f32() * 1000. / ms;
        if t >= 1. {
            return (target, false);
        }
        let curve = |u: f32, a: f32, b: f32| {
            3. * (1. - u) * (1. - u) * u * a + 3. * (1. - u) * u * u * b + u * u * u
        };
        let (mut lo, mut hi) = (0., 1.);
        for _ in 0..12 {
            let mid = (lo + hi) * 0.5;
            if curve(mid, x1, x2) < t {
                lo = mid
            } else {
                hi = mid
            }
        }
        (self.from + (target - self.from) * curve(hi, y1, y2), true)
    }
}

struct Grab {
    origin: POINT,
    cursor: POINT,
    moved: bool,
}
pub(super) struct Player {
    app: tauri::AppHandle,
    hwnd: HWND,
    decode: mpsc::Sender<Key>,
    desired: &'static str,
    waiting: Option<Key>,
    active: Option<Key>,
    art: Option<Art>,
    surface: Option<Surface>,
    scratch: Vec<u32>,
    plan: Plan,
    frame: Option<(Frame, i32)>,
    label: Option<(Label, Instant)>,
    dive: Dive,
    locked: bool,
    grab: Option<Grab>,
    hidden: Option<Instant>,
}
impl Player {
    pub(super) fn new(app: tauri::AppHandle, hwnd: HWND, sender: Sender) -> Self {
        let (decode, rx) = mpsc::channel::<Key>();
        let resolver = app.asset_resolver();
        std::thread::spawn(move || {
            while let Ok(first) = rx.recv() {
                let key = rx.try_iter().last().unwrap_or(first);
                let art = Art::load(key.1, key.0, |id| {
                    let asset = resolver.get(format!("{id}.webp"))?;
                    Image::decode(&asset.bytes)
                });
                sender.send(Command::Pal(Message::Ready(key, art)))
            }
        });
        let start = Instant::now();
        Self {
            app,
            hwnd,
            decode,
            desired: "doudou",
            waiting: None,
            active: None,
            art: None,
            surface: None,
            scratch: Vec::new(),
            plan: Plan {
                frames: vec![[96, 96, 0, 0, 0, 0, 199, 194]],
                loop_at: 0,
                start,
            },
            frame: None,
            label: None,
            dive: Dive {
                start,
                from: 0.,
                hide: false,
            },
            locked: true,
            grab: None,
            hidden: None,
        }
    }
    pub(super) fn command(&mut self, msg: Message) {
        let start = Instant::now();
        match msg {
            Message::Select(name, locked) => {
                self.locked = locked;
                if self.desired != name {
                    self.label = None;
                    self.desired = name;
                    self.frame = None;
                }
            }
            Message::Play(frames, loop_at) => {
                self.plan = Plan {
                    frames,
                    loop_at,
                    start,
                }
            }
            Message::Label(label) => {
                self.label = Some((label, start + Duration::from_millis(2100)));
                self.frame = None;
            }
            Message::Dive(hide) => {
                if hide != self.dive.hide {
                    self.dive = Dive {
                        start,
                        from: self.dive.sample(start).0,
                        hide,
                    };
                }
            }
            Message::Ready(key, art) => {
                if self.waiting == Some(key) {
                    if let Some(value) = art {
                        self.waiting = None;
                        self.active = Some(key);
                        self.art = Some(value);
                        self.frame = None;
                    }
                }
            }
        }
    }
    pub(super) unsafe fn message(&mut self, msg: &MSG) {
        if msg.hwnd != self.hwnd {
            return;
        }
        let mut at = POINT::default();
        match msg.message {
            WM_LBUTTONDOWN => {
                let mut pos = RECT::default();
                if GetWindowRect(self.hwnd, &mut pos).is_ok() && GetCursorPos(&mut at).is_ok() {
                    SetCapture(self.hwnd);
                    self.grab = Some(Grab {
                        origin: POINT {
                            x: pos.left,
                            y: pos.top,
                        },
                        cursor: at,
                        moved: false,
                    })
                }
            }
            WM_MOUSEMOVE if !self.locked => {
                let Some(grab) = &mut self.grab else { return };
                if msg.wParam.0 & 1 == 0 || GetCursorPos(&mut at).is_err() {
                    return;
                }
                let (dx, dy) = (at.x - grab.cursor.x, at.y - grab.cursor.y);
                if grab.moved || dx.abs() > 5 || dy.abs() > 5 {
                    grab.moved = true;
                    let _ = SetWindowPos(
                        self.hwnd,
                        None,
                        grab.origin.x + dx,
                        grab.origin.y + dy,
                        0,
                        0,
                        SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER,
                    );
                }
            }
            WM_LBUTTONUP => {
                ReleaseCapture();
                if self.grab.take().is_some_and(|g| !g.moved) {
                    if let Some(view) = self.app.get_webview_window("main") {
                        let _ = view.eval("window.dispatchEvent(new Event('kero-wave'))");
                    }
                }
            }
            WM_RBUTTONUP => crate::reveal(&self.app),
            _ => (),
        }
    }

    pub(super) unsafe fn draw(&mut self, now: Instant, paused: bool) -> Option<Instant> {
        if paused || !IsWindowVisible(self.hwnd).as_bool() {
            let hidden = *self.hidden.get_or_insert(now);
            if now - hidden < Duration::from_secs(30) {
                return Some(hidden + Duration::from_secs(30));
            }
            self.art = None;
            self.surface = None;
            self.active = None;
            self.waiting = None;
            return None;
        }
        if self.hidden.take().is_some() {
            self.frame = None
        }
        let mut rect = RECT::default();
        GetClientRect(self.hwnd, &mut rect).ok()?;
        if rect.right != rect.bottom || !(16..=768).contains(&rect.right) {
            return None;
        }
        let size = rect.right as usize;
        let key = (self.desired, size);
        if self.active == Some(key) {
            self.waiting = None;
        } else if self.waiting != Some(key) {
            self.waiting = Some(key);
            let _ = self.decode.send(key);
        }
        let art = self.art.as_ref()?;
        if self
            .surface
            .as_ref()
            .is_none_or(|s| s.size.cx != rect.right)
        {
            self.surface = Surface::new(rect.right, rect.right);
            self.frame = None;
            events::wake()
        }
        let surface = self.surface.as_mut()?;
        let (drop, moving) = self.dive.sample(now);
        let (frame, mut next) = self.plan.sample(now);
        if moving {
            let n = (now - self.dive.start).as_nanos() * 60 / 1_000_000_000;
            let step = Duration::from_nanos((((n + 1) * 1_000_000_000).div_ceil(60)) as u64);
            next = Some(self.dive.start + step);
        } else if self.dive.hide {
            next = None;
        }
        if let Some((_, end)) = &self.label {
            if *end <= now {
                self.label = None;
                self.frame = None;
            } else {
                next = Some(next.map_or(*end, |d| d.min(*end)))
            }
        }
        let state = (frame, (drop * size as f32).round() as i32);
        if self.frame == Some(state) {
            return next;
        }
        let out = surface.canvas().pixels;
        if art.size == size {
            art.draw(out, frame, drop)
        } else {
            // A slider or DPI change must update immediately, even while a
            // higher-quality texture is being prepared on the worker.
            self.scratch.resize(art.size * art.size, 0);
            art.draw(&mut self.scratch, frame, drop);
            for (y, row) in out.chunks_exact_mut(size).enumerate() {
                let src = y * art.size / size * art.size;
                for (x, p) in row.iter_mut().enumerate() {
                    *p = self.scratch[src + x * art.size / size]
                }
            }
        }
        if !self.dive.hide {
            if let Some((label, _)) = &self.label {
                label.draw(out, size)
            }
        }
        if surface.publish(self.hwnd, None, None) {
            self.frame = Some(state);
        } else {
            return Some(now + Duration::from_millis(100));
        }
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn loops_skip_still_pictures_and_never_repeat_the_intro() {
        let start = Instant::now();
        let (a, b, c) = ([0; 8], [1; 8], [2; 8]);
        let plan = Plan {
            frames: vec![a, a, a, b, c, c, c],
            loop_at: 3,
            start,
        };
        assert_eq!(
            plan.sample(start),
            (a, Some(start + Duration::from_millis(50)))
        );
        assert_eq!(plan.sample(start + Duration::from_millis(50)).0, b);
        assert_eq!(plan.sample(start + Duration::from_millis(75)).0, c);
        assert_eq!(plan.sample(start + Duration::from_millis(117)).0, b);
        assert_eq!(plan.sample(start + Duration::from_secs(3600)).0, c);
        let still = Plan {
            frames: vec![a],
            loop_at: 0,
            start,
        };
        assert_eq!(still.sample(start), (a, None));
    }
    #[test]
    fn hidden_before_switch_and_interruption_reverses_at_current_height() {
        let start = Instant::now();
        let down = Dive {
            start,
            from: 0.,
            hide: true,
        };
        assert_eq!(
            down.sample(start + Duration::from_millis(215)),
            (0.9, false)
        );
        let switch = start + Duration::from_millis(140);
        let from = down.sample(switch).0;
        assert!(from > 0. && from < 0.9);
        let up = Dive {
            start: switch,
            from,
            hide: false,
        };
        assert!((up.sample(switch).0 - from).abs() < 0.001);
        assert_eq!(up.sample(switch + Duration::from_millis(400)), (0., false));
    }
}
