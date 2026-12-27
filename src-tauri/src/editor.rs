//! All cross-process UIA queries run on this MTA worker. The foreground,
//! drag and animation paths never wait for an accessibility provider.
use super::{events, geometry, EditSignal, GetTickCount, ACTIVE, LAST_GENERATING};
use std::{
    sync::{
        atomic::Ordering,
        mpsc::{Receiver, Sender},
    },
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::{HWND, RECT},
    System::{Com::*, Variant::VARIANT},
    UI::Accessibility::*,
};

pub type Request = (usize, RECT, u64);
pub type Measurement = (u64, RECT, Option<Layout>, bool);
#[derive(Clone, Copy)]
pub struct Layout {
    pub frame: RECT,
    pub badge: Option<RECT>,
}

// Never inspect the text in the working badge. Match the compact capsule
// inside the dedicated banner row, not arbitrary chips, files or messages.
unsafe fn persistent_row(
    ui: &IUIAutomation,
    panel: &IUIAutomationElement,
    frame: RECT,
    edit: RECT,
) -> Option<(i32, RECT)> {
    let walker = ui.ControlViewWalker().ok()?;
    let row = walker.GetFirstChildElement(panel).ok()?;
    let r = row.CurrentBoundingRectangle().ok()?;
    if r.bottom > edit.top
        || r.top < frame.top - 5
        || r.bottom - r.top < 12
        || r.right - r.left < (edit.right - edit.left) * 2 / 3
        || edit.top - r.bottom > 64
    {
        return None;
    }
    let class = row.CurrentClassName().ok()?.to_string();
    if !class.contains("composer-inline-inset") && !class.contains("electron:grid") {
        return None;
    }
    let pane = walker.GetFirstChildElement(&row).ok()?;
    let class = pane.CurrentClassName().ok()?.to_string();
    if !class.contains("items-center")
        || !class.contains("whitespace-nowrap")
        || !class.contains("select-none")
    {
        return None;
    }
    let b = pane.CurrentBoundingRectangle().ok()?;
    if b.right <= b.left
        || b.left < r.left - 4
        || b.right > r.right + 4
        || b.bottom <= b.top
        || b.top < r.top - 20
        || b.bottom > r.bottom + 5
        || pane.CurrentIsOffscreen().ok()?.as_bool()
    {
        return None;
    }
    Some((r.bottom, b))
}

struct Editor {
    element: IUIAutomationElement,
    parent: Option<IUIAutomationElement>,
    rich: bool,
    last: Option<(RECT, RECT, Layout)>,
}
impl Editor {
    unsafe fn find(ui: &IUIAutomation, h: HWND, host: RECT) -> Option<Self> {
        let root = ui.ElementFromHandle(h).ok()?;
        let cond = ui
            .CreatePropertyCondition(
                UIA_ControlTypePropertyId,
                &VARIANT::from(UIA_EditControlTypeId.0),
            )
            .ok()?;
        let cache = ui.CreateCacheRequest().ok()?;
        for id in [
            UIA_BoundingRectanglePropertyId,
            UIA_ClassNamePropertyId,
            UIA_IsOffscreenPropertyId,
            UIA_IsPasswordPropertyId,
        ] {
            cache.AddProperty(id).ok()?;
        }
        let items = root
            .FindAllBuildCache(TreeScope_Descendants, &cond, &cache)
            .ok()?;
        let mut best = None;
        let mut score = 0;
        for i in 0..items.Length().ok()? {
            let Ok(el) = items.GetElement(i) else {
                continue;
            };
            let Ok(r) = el.CachedBoundingRectangle() else {
                continue;
            };
            if !inside(r, host)
                || el.CachedIsOffscreen().is_ok_and(|v| v.as_bool())
                || el.CachedIsPassword().is_ok_and(|v| v.as_bool())
            {
                continue;
            }
            let class = el
                .CachedClassName()
                .unwrap_or_default()
                .to_string()
                .to_ascii_lowercase();
            let rich = class.contains("prosemirror")
                || class.contains("tiptap")
                || class.contains("composer");
            if !rich
                && (r.bottom < host.bottom - (host.bottom - host.top) / 3
                    || r.right - r.left < (host.right - host.left) / 3)
            {
                continue;
            }
            let weight = r.bottom - host.top + if rich { 100000 } else { 0 };
            if weight > score {
                score = weight;
                best = Some((el, rich))
            }
        }
        let (element, rich) = best?;
        let parent = ui
            .ControlViewWalker()
            .and_then(|w| w.GetParentElement(&element))
            .ok();
        Some(Self {
            element,
            parent,
            rich,
            last: None,
        })
    }
    unsafe fn layout(&mut self, ui: &IUIAutomation, host: RECT) -> Option<Layout> {
        let edit = self.element.CurrentBoundingRectangle().ok()?;
        if !inside(edit, host) {
            return None;
        }
        let mut frame = edit;
        frame.top -= 14;
        let mut badge = None;
        if let Some(parent) = &self.parent {
            let panel = parent.CurrentBoundingRectangle().ok()?;
            if let Some((old, outer, cached)) = self.last {
                if old == edit && outer == panel {
                    return Some(cached);
                }
            }
            let inset = edit.top - panel.top;
            if panel.bottom >= edit.bottom
                && panel.bottom - edit.bottom < 200
                && panel.right - panel.left < edit.right - edit.left + 320
                && inset >= 3
            {
                if inset <= 75 {
                    frame = panel
                }
                if self.rich && (24..=240).contains(&inset) {
                    if let Some((edge, chip)) = persistent_row(ui, parent, panel, edit) {
                        frame = panel;
                        frame.top = edge;
                        badge = Some(chip);
                    }
                }
            }
            self.last = Some((edit, panel, Layout { frame, badge }));
        }
        Some(Layout { frame, badge })
    }
}

fn inside(r: RECT, host: RECT) -> bool {
    r.right - r.left >= 150
        && r.bottom - r.top >= 12
        && r.top >= host.top + 50
        && r.bottom <= host.bottom + 8
        && r.left >= host.left - 4
        && r.right <= host.right + 4
}

// Read only the accessible label of a nearby, compact action button.
unsafe fn is_stop(b: &IUIAutomationElement, bounds: RECT) -> bool {
    let Ok(rect) = b.CurrentBoundingRectangle() else {
        return false;
    };
    if rect.right < bounds.right - 125
        || rect.top < bounds.top - 12
        || rect.bottom > bounds.bottom + 180
        || !(12..=96).contains(&(rect.right - rect.left))
        || !b.CurrentIsOffscreen().is_ok_and(|v| !v.as_bool())
    {
        return false;
    }
    matches!(
        b.CurrentName()
            .unwrap_or_default()
            .to_string()
            .trim()
            .to_lowercase()
            .as_str(),
        "stop"
            | "stop generating"
            | "stop response"
            | "stop generating response"
            | "stop streaming"
            | "stop agent"
            | "stop generation"
            | "stop (esc)"
            | "停止"
            | "停止生成"
            | "停止响应"
            | "停止回复"
            | "停止回覆"
            | "停止回應"
            | "停止输出"
    )
}
unsafe fn find_stop(
    ui: &IUIAutomation,
    editor: &Editor,
    bounds: RECT,
) -> Option<IUIAutomationElement> {
    let walker = ui.ControlViewWalker().ok()?;
    let buttons = ui
        .CreatePropertyCondition(
            UIA_ControlTypePropertyId,
            &VARIANT::from(UIA_ButtonControlTypeId.0),
        )
        .ok()?;
    let mut panel = editor.parent.clone()?;
    // Search the outermost compact toolbar once instead of walking every
    // descendant repeatedly at every ancestor level.
    let mut toolbar = None;
    for _ in 0..6 {
        let Ok(r) = panel.CurrentBoundingRectangle() else {
            break;
        };
        if r.top < bounds.top - 180
            || r.bottom > bounds.bottom + 180
            || r.right - r.left > bounds.right - bounds.left + 350
        {
            break;
        }
        toolbar = Some(panel.clone());
        let Ok(next) = walker.GetParentElement(&panel) else {
            break;
        };
        panel = next;
    }
    let items = toolbar?.FindAll(TreeScope_Descendants, &buttons).ok()?;
    for i in (0..items.Length().ok()?).rev() {
        if let Ok(b) = items.GetElement(i) {
            if is_stop(&b, bounds) {
                return Some(b);
            }
        }
    }
    None
}
struct Watch {
    owner: usize,
    element: IUIAutomationElement,
    edit: IUIAutomationEventHandler,
}
impl Watch {
    unsafe fn attach(ui: &IUIAutomation, owner: usize, editor: &Editor) -> Option<Self> {
        let element = editor.element.clone();
        let edit: IUIAutomationEventHandler = EditSignal(owner).into();
        ui.AddAutomationEventHandler(
            UIA_Text_TextChangedEventId,
            &element,
            TreeScope_Element,
            None,
            &edit,
        )
        .ok()?;
        // A UIA bounding-rectangle subscription installs a desktop-wide
        // property hook in UIAutomationCore. Every layered-window presentation
        // looks like a location change there. events.rs instead accepts only
        // host notifications and keeps this subscription for real edits.
        Some(Self {
            owner,
            element,
            edit,
        })
    }
    unsafe fn detach(self, ui: &IUIAutomation) {
        let _ =
            ui.RemoveAutomationEventHandler(UIA_Text_TextChangedEventId, &self.element, &self.edit);
    }
}

pub unsafe fn run(rx: Receiver<Request>, send: Sender<Measurement>) {
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    let Ok(ui): windows_core::Result<IUIAutomation> =
        CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
    else {
        return;
    };
    let mut watch: Option<Watch> = None;
    let mut editor: Option<Editor> = None;
    let mut stop: Option<IUIAutomationElement> = None;
    let mut refresh = Instant::now();
    let mut probe = refresh;
    let mut generation = 0;
    while let Ok((id, rect, token)) = rx.recv() {
        let h = HWND(id as _);
        if token != generation || id == 0 {
            if let Some(old) = watch.take() {
                old.detach(&ui)
            }
            generation = token;
            editor = None;
            stop = None;
            probe = Instant::now();
        }
        if id == 0 {
            continue;
        }
        // A full Chromium FindAll can take over a second. Revalidate the
        // current element in place; only rediscover a missing/replaced editor.
        if Instant::now() >= refresh {
            if let Some(e) = editor.as_mut() {
                if !e.element.CurrentIsOffscreen().is_ok_and(|v| !v.as_bool()) {
                    editor = None;
                } else {
                    e.last = None;
                }
            }
            refresh = Instant::now() + Duration::from_secs(5);
        }
        let mut layout = editor.as_mut().and_then(|e| e.layout(&ui, rect));
        let rediscover = layout.is_none();
        if rediscover {
            editor = Editor::find(&ui, h, rect);
            layout = editor.as_mut().and_then(|e| e.layout(&ui, rect));
            if editor.is_none() {
                if let Some(old) = watch.take() {
                    old.detach(&ui);
                }
                stop = None;
            }
            refresh = Instant::now() + Duration::from_secs(5);
        }
        if let Some(e) = editor.as_ref().filter(|_| rediscover || watch.is_none()) {
            if !watch.as_ref().is_some_and(|w| {
                w.owner == id
                    && ui
                        .CompareElements(&w.element, &e.element)
                        .is_ok_and(|v| v.as_bool())
            }) {
                if let Some(old) = watch.take() {
                    old.detach(&ui)
                }
                stop = None;
                watch = Watch::attach(&ui, id, e);
            }
        }
        // Release placement first. A slow button provider should never hold a
        // sidebar or a new line at the previous anchor.
        if send
            .send((token, rect, layout, geometry(h) == Some(rect)))
            .is_err()
        {
            break;
        }
        events::wake();
        if Instant::now() >= probe && ACTIVE.load(Ordering::Relaxed) == id {
            if let Some((e, (bounds, _, _))) = editor.as_ref().and_then(|e| e.last.map(|m| (e, m)))
            {
                if !stop.as_ref().is_some_and(|b| is_stop(b, bounds)) {
                    stop = find_stop(&ui, e, bounds);
                }
                if stop.is_some() && ACTIVE.load(Ordering::Relaxed) == id {
                    LAST_GENERATING.store(GetTickCount(), Ordering::Relaxed);
                    events::wake();
                }
            }
            probe = Instant::now() + Duration::from_millis(if stop.is_some() { 500 } else { 620 });
        }
    }
    if let Some(old) = watch {
        old.detach(&ui)
    }
}
