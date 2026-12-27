//! Native, non-activating layered windows. Only this thread owns GDI
//! objects. Placement remains in the tracker, never in the animation loop.
#[path = "companion.rs"]
mod companion;
use crate::{
    events,
    paint::{Canvas, Damage, Image, Region, Scene},
    GetDpiForWindow,
};
use std::{
    io,
    ptr::null_mut,
    sync::mpsc,
    time::{Duration, Instant},
};
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM},
        Graphics::Gdi::*,
        System::Threading::GetCurrentThreadId,
        UI::WindowsAndMessaging::*,
    },
};

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: *const u16) -> HINSTANCE;
}

const PULSE: u32 = WM_APP + 51;
enum Command {
    Pal(companion::Message),
    Scene(Scene),
    Pause(u8),
    Ready(Scene, Option<Image>),
    Clear,
    Burst(RECT, Burst, usize),
}
#[derive(Clone)]
pub struct Sender {
    tx: mpsc::Sender<Command>,
    thread: u32,
}
impl Sender {
    fn send(&self, cmd: Command) {
        if self.tx.send(cmd).is_ok() {
            unsafe {
                let _ = PostThreadMessageW(self.thread, PULSE, WPARAM(0), LPARAM(0));
            }
        }
    }
    pub fn scene(&self, scene: Scene) {
        self.send(Command::Scene(scene))
    }
    pub fn pause(&self, mask: u8) {
        self.send(Command::Pause(mask))
    }
    pub fn clear(&self) {
        self.send(Command::Clear)
    }
    pub fn burst(&self, r: RECT, x: i32, y: i32, dpi: u32, foreground: HWND) {
        let burst = Burst {
            x: x as f32,
            y: y as f32,
            dpr: scale(dpi),
            side: 1.,
            at: Instant::now(),
        };
        self.send(Command::Burst(r, burst, foreground.0 as usize));
    }
}
fn scale(dpi: u32) -> f32 {
    (dpi as f32 / 96.).clamp(1., 4.)
}

unsafe extern "system" fn proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST if GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT.0 != 0 => {
            LRESULT(HTTRANSPARENT as isize)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_ERASEBKGND => LRESULT(1),
        WM_CLOSE => LRESULT(0),
        _ => DefWindowProcW(h, msg, w, l),
    }
}

unsafe fn windows() -> io::Result<[HWND; 4]> {
    let instance = GetModuleHandleW(std::ptr::null());
    let class = w!("KeroPalsNativeLayer");
    let wc = WNDCLASSW {
        hInstance: instance,
        lpszClassName: class,
        lpfnWndProc: Some(proc),
        ..Default::default()
    };
    if RegisterClassW(&wc) == 0 {
        return Err(io::Error::last_os_error());
    }
    let create = |title: PCWSTR, style: WINDOW_EX_STYLE| {
        CreateWindowExW(
            WS_EX_LAYERED | style | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            class,
            title,
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            Some(instance),
            None,
        )
        .map_err(|e| io::Error::other(e.to_string()))
    };
    Ok([
        create(w!("Kero Pals · 聊天背景"), WS_EX_TRANSPARENT)?,
        create(w!("Kero Pals · Claude 聊天背景"), WS_EX_TRANSPARENT)?,
        create(w!("Kero Pals · 光标特效"), WS_EX_TRANSPARENT)?,
        create(w!("Kero Pals"), WINDOW_EX_STYLE(0))?,
    ])
}

struct Surface {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    size: SIZE,
    damage: Damage,
}
impl Surface {
    unsafe fn new(w: i32, h: i32) -> Option<Self> {
        // Bound allocations for bogus/minimized geometry and virtual screens.
        if w < 1 || h < 1 || w.checked_mul(h)? > 36_000_000 {
            return None;
        }
        let dc = CreateCompatibleDC(None);
        if dc.0.is_null() {
            return None;
        }
        let mut info = BITMAPINFO::default();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        };
        let mut ptr = null_mut();
        let Ok(bitmap) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut ptr, None, 0)
        else {
            let _ = DeleteDC(dc);
            return None;
        };
        let old = SelectObject(dc, HGDIOBJ(bitmap.0));
        if old.0.is_null() || ptr.is_null() {
            if !old.0.is_null() {
                SelectObject(dc, old);
            }
            let _ = DeleteObject(HGDIOBJ(bitmap.0));
            let _ = DeleteDC(dc);
            return None;
        }
        Some(Self {
            dc,
            bitmap,
            old,
            bits: ptr.cast(),
            size: SIZE { cx: w, cy: h },
            damage: Damage::default(),
        })
    }
    fn canvas(&mut self) -> Canvas<'_> {
        // BI_RGB at 32 bpp is top-down and tightly packed. CreateDIBSection
        // owns this allocation for the lifetime of this non-Send surface.
        let (width, height) = (self.size.cx, self.size.cy);
        let pixels =
            unsafe { std::slice::from_raw_parts_mut(self.bits, (width * height) as usize) };
        Canvas {
            width,
            height,
            pixels,
            damage: &mut self.damage,
        }
    }
    unsafe fn publish(&self, h: HWND, dst: Option<POINT>, dirty: Option<Region>) -> bool {
        let origin = POINT::default();
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let region = dirty.map(|r| RECT {
            left: r.left,
            top: r.top,
            right: r.right,
            bottom: r.bottom,
        });
        let info = UPDATELAYEREDWINDOWINFO {
            cbSize: std::mem::size_of::<UPDATELAYEREDWINDOWINFO>() as u32,
            pptDst: dst.as_ref().map_or(std::ptr::null(), |p| p),
            psize: &self.size,
            hdcSrc: self.dc,
            pptSrc: &origin,
            pblend: &blend,
            dwFlags: ULW_ALPHA,
            prcDirty: region.as_ref().map_or(std::ptr::null(), |r| r),
            ..Default::default()
        };
        UpdateLayeredWindowIndirect(h, &info).as_bool()
    }
    unsafe fn present_changes(&self, h: HWND, previous: [Option<Region>; 2]) {
        for (old, current) in previous.into_iter().zip(self.damage.boxes) {
            if let Some(area) = Region::merge(old, current) {
                if !self.publish(h, None, Some(area)) {
                    self.publish(h, None, None);
                    break;
                }
            }
        }
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(HGDIOBJ(self.bitmap.0));
            let _ = DeleteDC(self.dc);
        }
    }
}

fn schedule(due: Instant, now: Instant, fps: u32) -> Instant {
    let step = Duration::from_nanos(1_000_000_000 / fps as u64);
    if due <= now && now - due < step {
        due + step
    } else {
        now + step
    }
}

struct Wall {
    surface: Surface,
    scene: Scene,
    dpr: f32,
    due: Instant,
}
impl Wall {
    unsafe fn draw(
        slot: &mut Option<Self>,
        hwnd: HWND,
        image: &Image,
        scene: Scene,
        now: Instant,
        t: f32,
    ) -> Option<Instant> {
        let mut rect = RECT::default();
        GetClientRect(hwnd, &mut rect).ok()?;
        let (w, h) = (rect.right, rect.bottom);
        let dpr = scale(GetDpiForWindow(hwnd));
        let changed = slot.as_ref().is_none_or(|s| {
            s.scene != scene || s.dpr != dpr || s.surface.size.cx != w || s.surface.size.cy != h
        });
        if changed {
            let mut surface = Surface::new(w, h)?;
            image.cover(surface.canvas().pixels, w as usize, h as usize);
            *slot = Some(Self {
                surface,
                scene,
                dpr,
                due: now,
            });
        }
        let wall = slot.as_mut()?;
        if now >= wall.due {
            let mut canvas = wall.surface.canvas();
            let old = canvas.damage.restore(canvas.pixels);
            canvas.particles(scene, t, dpr);
            if changed {
                if !wall.surface.publish(hwnd, None, None) {
                    *slot = None;
                    return Some(now + Duration::from_millis(200));
                }
            } else {
                wall.surface.present_changes(hwnd, old)
            }
            wall.due = schedule(wall.due, now, scene.fps());
        }
        Some(wall.due)
    }
}

struct Burst {
    x: f32,
    y: f32,
    dpr: f32,
    side: f32,
    at: Instant,
}
#[derive(Default)]
struct Effects {
    surface: Option<Surface>,
    area: Option<RECT>,
    bursts: Vec<Burst>,
    alternate: bool,
    due: Option<Instant>,
}
impl Effects {
    unsafe fn reset(&mut self, h: HWND) {
        if self.area.is_some() {
            let _ = ShowWindow(h, SW_HIDE);
        }
        self.surface = None;
        self.bursts.clear();
        self.area = None;
        self.due = None;
    }
    unsafe fn push(&mut self, h: HWND, area: RECT, mut event: Burst) {
        if self.area != Some(area) {
            self.reset(h);
            self.area = Some(area)
        }
        if self.bursts.len() == 12 {
            self.bursts.remove(0);
        }
        self.alternate = !self.alternate;
        if self.alternate {
            event.side = -1.
        }
        self.bursts.push(event);
        if self.due.is_none() {
            self.due = Some(Instant::now())
        }
    }
    unsafe fn draw(&mut self, h: HWND, now: Instant) -> Option<Instant> {
        let due = self.due?;
        if due > now {
            return Some(due);
        }
        let area = self.area?;
        self.bursts
            .retain(|b| now.saturating_duration_since(b.at) < Duration::from_millis(440));
        if self.bursts.is_empty() {
            self.reset(h);
            return None;
        }
        let first = self.surface.is_none();
        if first {
            self.surface = Surface::new(area.right - area.left, area.bottom - area.top);
            if let Some(s) = &mut self.surface {
                s.canvas().pixels.fill(0)
            } else {
                self.reset(h);
                return None;
            }
        }
        let surface = self.surface.as_mut()?;
        let mut canvas = surface.canvas();
        let old = canvas.damage.restore(canvas.pixels);
        for b in &self.bursts {
            canvas.caret(
                b.x,
                b.y,
                b.side,
                now.saturating_duration_since(b.at).as_secs_f32(),
                b.dpr,
            );
        }
        if first {
            if !surface.publish(
                h,
                Some(POINT {
                    x: area.left,
                    y: area.top,
                }),
                None,
            ) {
                self.reset(h);
                return None;
            }
            let _ = SetWindowPos(
                h,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW | SWP_NOOWNERZORDER,
            );
        } else {
            surface.present_changes(h, old)
        }
        self.due = Some(schedule(due, now, 60));
        self.due
    }
}

type Ready = mpsc::SyncSender<io::Result<(Sender, [usize; 2], usize)>>;
pub fn start(app: tauri::AppHandle) -> io::Result<(Sender, [usize; 2], usize)> {
    let (tx, rx) = mpsc::sync_channel(1);
    std::thread::Builder::new()
        .name("kero-native".into())
        .spawn(move || unsafe { run(app, tx) })?;
    rx.recv()
        .map_err(|_| io::Error::other("Unable to create native surfaces"))?
}

unsafe fn run(app: tauri::AppHandle, ready: Ready) {
    let handles = match windows() {
        Ok(handles) => handles,
        Err(e) => {
            let _ = ready.send(Err(e));
            return;
        }
    };
    let _hooks = events::Hooks::install();
    let (tx, rx) = mpsc::channel();
    let sender = Sender {
        tx,
        thread: GetCurrentThreadId(),
    };
    let fx = handles[2];
    let walls = [handles[0], handles[1]];
    if ready
        .send(Ok((
            sender.clone(),
            walls.map(|h| h.0 as usize),
            handles[3].0 as usize,
        )))
        .is_err()
    {
        return;
    }
    let mut pal = companion::Player::new(app.clone(), handles[3], sender.clone());
    // Decode off the window thread. Coalesce quick scene changes and retain
    // only the most recent shared texture while a wallpaper is displayed.
    let (decode, requests) = mpsc::channel::<Scene>();
    std::thread::spawn(move || {
        while let Ok(first) = requests.recv() {
            let scene = requests.try_iter().last().unwrap_or(first);
            let asset = app
                .asset_resolver()
                .get(format!("scn-{}.webp", scene.name()));
            let image = asset.and_then(|file| Image::decode(&file.bytes));
            sender.send(Command::Ready(scene, image));
        }
    });
    let mut layers = [None, None];
    let mut effects = Effects::default();
    let start = Instant::now();
    let mut scene = Scene::Aurora;
    let mut requested = None;
    let mut image = None;
    let mut paused = 0;
    let mut msg = MSG::default();
    loop {
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            if msg.message == WM_QUIT {
                return;
            }
            if msg.message != PULSE || !msg.hwnd.0.is_null() {
                pal.message(&msg);
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        for command in rx.try_iter() {
            match command {
                Command::Pal(msg) => pal.command(msg),
                Command::Pause(mask) => paused = mask,
                Command::Scene(next) => {
                    if scene != next {
                        scene = next;
                        image = None;
                        requested = None
                    }
                }
                Command::Ready(which, result) => {
                    if which == scene {
                        image = result
                    }
                }
                Command::Clear => effects.reset(fx),
                Command::Burst(area, b, fg) => {
                    if GetForegroundWindow().0 as usize == fg {
                        effects.push(fx, area, b)
                    }
                }
            }
        }
        let now = Instant::now();
        let mut due = effects.draw(fx, now);
        if let Some(deadline) = pal.draw(now, paused & 4 != 0) {
            due = Some(due.map_or(deadline, |old| old.min(deadline)))
        }
        let mut any = false;
        for i in 0..2 {
            if !IsWindowVisible(walls[i]).as_bool() || paused & (1 << i) != 0 {
                layers[i] = None;
                continue;
            }
            any = true;
            if requested != Some(scene) {
                requested = Some(scene);
                let _ = decode.send(scene);
            }
            if let Some(art) = &image {
                if let Some(deadline) = Wall::draw(
                    &mut layers[i],
                    walls[i],
                    art,
                    scene,
                    now,
                    (now - start).as_secs_f32(),
                ) {
                    due = Some(due.map_or(deadline, |old| old.min(deadline)));
                }
            }
        }
        if !any {
            image = None;
            requested = None
        }
        // No visible effects => no frame timer. Show, resize, foreground and
        // input events all wake the same message queue.
        let wait = due.map_or(u32::MAX, |deadline| {
            let us = deadline
                .saturating_duration_since(Instant::now())
                .as_micros();
            us.div_ceil(1000) as u32
        });
        let _ = MsgWaitForMultipleObjectsEx(None, wait, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
    }
}
