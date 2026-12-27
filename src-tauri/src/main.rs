#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use std::{sync::atomic::{AtomicU8,Ordering},time::{Duration,Instant}};
mod tap;
mod events;
mod editor;
mod paint;
mod sprite;
mod overlay;
mod caret;
mod input_policy;
mod motion; use motion::Motion; use tauri::{AppHandle, Manager};
use windows::{core::PWSTR, Win32::{
    Foundation::{CloseHandle,RECT,HWND,POINT},
    Graphics::Gdi::ClientToScreen,
    System::Threading::*,
    UI::{Accessibility::*,WindowsAndMessaging::*}
}};
const SHOW:u8=1;
const LOCK:u8=2;
const EFFECT:u8=4;
static FLAGS:AtomicU8=AtomicU8::new(0);

// Observe edit notifications only. No key codes or input values are requested.
use std::sync::atomic::{AtomicU32,AtomicUsize};
static PET_SIZE:AtomicU8=AtomicU8::new(136);
static DOCK:AtomicU8=AtomicU8::new(2);
static OFFSETS:std::sync::Mutex<[[i32;2];2]>=std::sync::Mutex::new([[0;2];2]);
static PREVIEW:AtomicUsize=AtomicUsize::new(usize::MAX);
static WALLS_VISIBLE:AtomicU8=AtomicU8::new(0);
static AVAILABLE:AtomicU8=AtomicU8::new(0);
static PREFERRED:AtomicU8=AtomicU8::new(0);
static SLEEP:AtomicU32=AtomicU32::new(5);
static LAST_EDIT:AtomicU32=AtomicU32::new(0);
static LAST_GENERATING:AtomicU32=AtomicU32::new(0);
static ACTIVE:AtomicUsize=AtomicUsize::new(0);
static INPUT_HOST:AtomicUsize=AtomicUsize::new(0);
#[repr(C)]
struct LastInput { size:u32, time:u32 }
#[link(name="user32")]
extern "system" {
    fn GetLastInputInfo(data:*mut LastInput)->i32;
    fn GetDpiForWindow(hwnd:HWND)->u32;
}
#[link(name="kernel32")]
extern "system" {fn GetTickCount()->u32;}

#[windows_core::implement(IUIAutomationEventHandler)]
struct EditSignal(usize);
impl IUIAutomationEventHandler_Impl for EditSignal_Impl {
    fn HandleAutomationEvent(&self,sender:windows_core::Ref<IUIAutomationElement>,_:UIA_EVENT_ID)->windows_core::Result<()> {
        unsafe {
            if self.0==INPUT_HOST.load(Ordering::Relaxed) && self.0==ACTIVE.load(Ordering::Relaxed)
                && sender.as_ref().is_some_and(|el|el.CurrentHasKeyboardFocus().is_ok_and(|x|x.as_bool())) {
                LAST_EDIT.store(GetTickCount(),Ordering::Relaxed);
                events::layout();
            }
        }
        Ok(())
    }
}
#[tauri::command]
fn activity()->(bool,u32,bool,u8,u8,u8) {
    unsafe{
        let now=GetTickCount();
        let mut input=LastInput{size:8,time:now};
        GetLastInputInfo(&mut input);
        let last=LAST_EDIT.load(Ordering::Relaxed);
        let focused=ACTIVE.load(Ordering::Relaxed);
        // Focus was checked at the edit event. An IME popup between two
        // polls must not interrupt the current typing clip.
        let generating=LAST_GENERATING.load(Ordering::Relaxed);
        (focused!=0 && last!=0 && now.wrapping_sub(last)<2600,now.wrapping_sub(input.time),
         focused!=0 && generating!=0 && now.wrapping_sub(generating)<1500,
         WALLS_VISIBLE.load(Ordering::Relaxed),AVAILABLE.load(Ordering::Relaxed),PREFERRED.load(Ordering::Relaxed))
    }
}

fn reveal(app:&AppHandle){
    if let Some(w)=app.get_webview_window("main"){
        let _=w.show();let _=w.unminimize();let _=w.set_focus();
    }
}
#[tauri::command]
fn animate(layer:tauri::State<'_,overlay::Sender>,frames:Vec<sprite::Frame>,loop_at:usize){
    layer.play(frames,loop_at)
}
#[tauri::command]
fn feedback(layer:tauri::State<'_,overlay::Sender>,width:usize,rgba:Vec<u8>){
    layer.feedback(width,rgba)
}
fn physical_size(h:HWND)->i32{
    let dpi=unsafe{GetDpiForWindow(h)}.clamp(96,384);
    (PET_SIZE.load(Ordering::Relaxed) as i32*dpi as i32+48)/96
}
// Newer runtimes can shed hidden preview resources without suspending
// storage, interaction or automatic update handling on the settings page.
fn memory_target(view:&tauri::WebviewWindow,shown:bool){
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    use windows_core::Interface;
    let _=view.with_webview(move|webview|unsafe{
        let Ok(core)=webview.controller().CoreWebView2() else{return};
        if let Ok(core)=core.cast::<ICoreWebView2_19>(){
            let _=core.SetMemoryUsageTargetLevel(if shown{COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL}
                else{COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW});
        }
    });
}
#[tauri::command]
fn quit(app:AppHandle){app.exit(0)}
#[tauri::command]
fn configure(layer:tauri::State<'_,overlay::Sender>,scene:String,sleep:u32,visible:bool,locked:bool,effect:bool,dock:u8,calibration:[[i32;2];2],preview:Option<usize>,typing_fx:bool,tap_volume:u8,pet:String,size:u8){
    PET_SIZE.store(size.clamp(98,168),Ordering::Relaxed);
    layer.companion(&pet,locked);
    layer.scene(paint::Scene::named(&scene));
    SLEEP.store(sleep.min(1440),Ordering::Relaxed);
    caret::configure(typing_fx,tap_volume);
    *OFFSETS.lock().unwrap()=calibration;
    PREVIEW.store(preview.unwrap_or(usize::MAX),Ordering::Relaxed);
    DOCK.store(dock.min(2),Ordering::Relaxed);
    FLAGS.store(visible as u8 * SHOW | locked as u8 * LOCK | effect as u8 * EFFECT,Ordering::Relaxed);
    events::wake();
}

#[link(name="dwmapi")]
extern "system" {fn DwmGetWindowAttribute(h:HWND,attr:u32,value:*mut u32,size:u32)->i32;}

unsafe fn geometry(h:HWND)->Option<RECT>{
    if h.0.is_null() || IsIconic(h).as_bool() || !IsWindowVisible(h).as_bool(){return None}
    let mut cloaked=0;
    if DwmGetWindowAttribute(h,14,&mut cloaked,4)==0 && cloaked!=0{return None}
    let mut rect=RECT::default();GetClientRect(h,&mut rect).ok()?;
    let mut origin=POINT::default();
    if !ClientToScreen(h,&mut origin).as_bool() || rect.right<310 || rect.bottom<250{return None}
    Some(RECT{left:origin.x,top:origin.y,right:origin.x+rect.right,bottom:origin.y+rect.bottom})
}
unsafe fn process_path(h:HWND)->Option<String>{
    let mut pid=0;
    GetWindowThreadProcessId(h,Some(&mut pid));
    let p=OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION,false,pid).ok()?;
    let mut buf=[0u16;1024];let mut n=buf.len() as u32;
    let result=QueryFullProcessImageNameW(p,PROCESS_NAME_WIN32,PWSTR(buf.as_mut_ptr()),&mut n);
    let _=CloseHandle(p);result.ok()?;
    Some(String::from_utf16_lossy(&buf[..n as usize]).to_ascii_lowercase())
}
unsafe fn input_popup(h:HWND)->bool{
    let mut class=[0u16;96];
    let len=GetClassNameW(h,&mut class) as usize;
    if matches!(&*String::from_utf16_lossy(&class[..len]),"IME"|"MSCTFIME UI"|"CiceroUIWndFrame"|"Microsoft.IME.CandidateWindow"){
        return true
    }
    process_path(h).is_some_and(|path|{
        matches!(path.rsplit('\\').next(),Some("textinputhost.exe"|"chsime.exe"|"chtime.exe"|"ctfmon.exe"))
    })
}
unsafe fn kind(h:HWND)->Option<usize>{
    let path=process_path(h)?;
    if path.ends_with("\\chatgpt.exe") || path.ends_with("\\codex.exe"){Some(0)}else if path.ends_with("\\claude.exe"){Some(1)}else{None}
}

// Only suspend drawing if an opaque foreground window covers the entire host.
// A partially visible chat (including a side-by-side pair) keeps animating.
unsafe fn covers(fg:HWND,host:HWND,r:RECT)->bool{
    if fg==host || fg.0.is_null() || IsIconic(fg).as_bool() ||
        GetWindowLongW(fg,GWL_EXSTYLE) as u32 & (WS_EX_TRANSPARENT|WS_EX_LAYERED|WS_EX_TOOLWINDOW).0!=0{return false}
    let mut front=RECT::default();
    GetWindowRect(fg,&mut front).is_ok() && front.left<=r.left && front.top<=r.top &&
        front.right>=r.right && front.bottom>=r.bottom
}

unsafe fn hide(h:HWND){
    if IsWindowVisible(h).as_bool(){let _=ShowWindowAsync(h,SW_HIDE);}
}
// A docked pet stays above the active client during IME repaints. Change
// bands only on focus transitions, never raise it repeatedly over popups.
unsafe fn set_order(window:HWND,after:HWND) {
    let _=SetWindowPos(window,Some(after),0,0,0,0,
        SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE|SWP_ASYNCWINDOWPOS|SWP_NOOWNERZORDER);
}
// None means foreground/free placement. Otherwise sit just above the client.
unsafe fn place(h:HWND,r:RECT,below:Option<HWND>){
    let mut old=RECT::default();
    let prev=below.and_then(|b|GetWindow(b,GW_HWNDPREV).ok()).unwrap_or(HWND_TOP);
    let ordered=if below.is_none(){
        GetWindowLongW(h,GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0!=0
    }else{prev==h};
    let visible=IsWindowVisible(h).as_bool();
    let unchanged=GetWindowRect(h,&mut old).is_ok() && old==r;
    if ordered && unchanged && visible{return}
    let after=if below.is_none(){HWND_TOPMOST}
        else if prev!=HWND_TOP && GetWindowLongW(prev,GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0!=0 {HWND_TOP}
        else{prev};
    let mut flags=SWP_NOACTIVATE|SWP_ASYNCWINDOWPOS|SWP_NOOWNERZORDER;
    if !visible {flags|=SWP_SHOWWINDOW}
    if unchanged {flags|=SWP_NOMOVE|SWP_NOSIZE}
    if ordered {flags|=SWP_NOZORDER}
    let _=SetWindowPos(h,Some(after),r.left,r.top,r.right-r.left,r.bottom-r.top,flags);
}
// Run potentially blocking accessibility calls separately from window placement.
unsafe fn track(pal:HWND,walls:[HWND;2],settings:HWND,view:tauri::WebviewWindow,layer:overlay::Sender){
    events::bind();
    let (tx,rx)=std::sync::mpsc::channel::<editor::Request>();
    let (send,results)=std::sync::mpsc::channel();
    std::thread::Builder::new().name("kero-editor".into()).spawn(move||editor::run(rx,send))
        .expect("Unable to start editor tracking");
    let mut previous:Option<(HWND,RECT)>=None;
    let mut generation=0u64;
    let mut pending=false;
    let mut last_flags=0;
    let mut anchor=motion::AnchorFilter::default();
    let mut front=None;
    let mut motion=Motion::default();
    let mut now=Instant::now();
    let mut next_query=now;
    let mut missing_since=None;
    let mut clients=[HWND::default();2];
    let mut selected=None;
    let mut scan=now;
    let mut foreground=HWND::default();
    let mut observed=HWND::default();
    let mut popup=false;
    let mut null_since=Instant::now();
    let mut wall_front=[false;2];
    let mut dive:Option<Instant>=None;
    let mut landed=None;
    let mut last_client=None;
    let mut anchors=[None;2];
    let mut last_move=now;
    let mut active=false;
    let mut fast_until=now;
    let mut visibility=None;
    let mut last_state=None;
    let mut badge=None;
    let mut covered=false;
    let mut paused=0;
    loop{
        let mut delay=if now<fast_until {10} else if !events::hooked(){48}
            else if !active{800}else if covered{450}else{185};
        if active && !pending && next_query>now && now>=fast_until{
            delay=delay.min(next_query.duration_since(now).as_millis().max(1) as u64);
        }
        std::thread::park_timeout(Duration::from_millis(delay));
        let dt=now.elapsed().as_secs_f64();now=Instant::now();
        let layout_changed=events::take_layout();
        if layout_changed {next_query=now}
        // A hidden WebView can remain visible to Chromium. Publish visibility
        // and activity edges rather than waking React eight times a second.
        let sample=activity();
        let sleep=SLEEP.load(Ordering::Relaxed);
        let state=(sample.0,sleep!=0 && sample.1>=sleep*60_000,sample.2,sample.3,sample.4,sample.5);
        let visible=IsWindowVisible(settings).as_bool() && !IsIconic(settings).as_bool();
        let changed=visibility!=Some(visible);
        if changed || last_state!=Some(state){
            let mut script=String::new();
            if changed{
                memory_target(&view,visible);
                script=format!("window.__keroHidden={};window.dispatchEvent(new Event('kero-visibility'));",!visible)
            }
            let data=serde_json::to_string(&sample).unwrap();
            script.push_str(&format!("window.dispatchEvent(new CustomEvent('kero-activity',{{detail:{data}}}));"));
            if view.eval(script).is_ok(){
                visibility=Some(visible);
                last_state=Some(state)
            }
        }
        let flags=FLAGS.load(Ordering::Relaxed);
        let lock=flags&LOCK!=0;
        let show=flags&SHOW!=0;
        if !show {hide(pal)}
        if !lock && show{
            let mut p=RECT::default();
            let _=GetWindowRect(pal,&mut p);
            let size=physical_size(pal);
            if last_flags&LOCK!=0 || last_flags&SHOW==0{
                let mut work=RECT::default();
                if SystemParametersInfoW(SPI_GETWORKAREA,0,Some((&mut work as *mut RECT).cast()),SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)).is_ok(){
                    place(pal,RECT{left:work.right-24-size,top:work.bottom-10-size,right:work.right-24,bottom:work.bottom-10},None)
                }
            }else if p.right-p.left!=size{
                place(pal,RECT{right:p.left+size,bottom:p.top+size,..p},None)
            }
        }
        if (flags^last_flags)&(LOCK|SHOW)!=0 {
            if !show && previous.is_some(){
                generation=generation.wrapping_add(1);
                let _=tx.send((0,RECT::default(),generation));
                pending=false;
            }
            previous=None;dive=None;landed=None;last_client=None;
            layer.dive(false);
            if lock && last_flags&LOCK==0 {set_order(pal,HWND_NOTOPMOST)}
            if !lock {front=None}
        }
        last_flags=flags;
        let raw=GetForegroundWindow();
        if raw!=observed {
            observed=raw;
            null_since=now;
            // Inspect only on a foreground change, never on a keypress.
            popup=!raw.0.is_null() && !clients.contains(&raw) && input_popup(raw);
        }
        let keep=motion::keep_input_owner(!foreground.0.is_null() && clients.contains(&foreground),
            popup,raw.0.is_null(),null_since.elapsed().as_millis());
        let fg=if keep {foreground}else{raw};
        if fg!=foreground && !fg.0.is_null() && clients.contains(&fg) {
            selected=clients.iter().position(|w|*w==fg);
            foreground=fg;
        }
        if events::take_scan() || now>=scan || fg!=foreground {
            foreground=fg;
            scan=now+Duration::from_millis(if events::hooked(){3500}else{1000});
            let mut found=[HWND::default();2];
            let mut cursor=GetTopWindow(None).ok();
            for _ in 0..512 {
                let Some(w)=cursor else{break};
                cursor=GetWindow(w,GW_HWNDNEXT).ok();
                if !IsWindowVisible(w).as_bool() || IsIconic(w).as_bool(){continue}
                let mut class=[0u16;64];
                let n=GetClassNameW(w,&mut class) as usize;
                if !String::from_utf16_lossy(&class[..n]).starts_with("Chrome_WidgetWin_"){continue}
                // Ignore temporary tool and owned popup windows, including
                // Chromium input suggestions belonging to the same process.
                if GetWindowLongW(w,GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0!=0 ||
                   GetWindow(w,GW_OWNER).is_ok_and(|owner|!owner.0.is_null()){continue}
                if let Some(i)=kind(w) {
                    if found[i].0.is_null() && geometry(w).is_some(){found[i]=w}
                }
                if found.iter().all(|x|!x.0.is_null()){break}
            }
            if !fg.0.is_null(){
                if let Some(i)=found.iter().position(|w|*w==fg){selected=Some(i)}
            }
            clients=found;
            events::clients(clients);
        }
        let rects=clients.map(|w|geometry(w));
        // Calibrate a specific open client without making it take focus.
        let available=rects[0].is_some() as u8 | ((rects[1].is_some() as u8)<<1);
        let preferred=motion::target(available,selected,None);
        AVAILABLE.store(available,Ordering::Relaxed);
        PREFERRED.store(preferred.unwrap_or(0) as u8,Ordering::Relaxed);
        let preview=(fg==settings && lock).then(||PREVIEW.load(Ordering::Relaxed));
        let target=motion::target(available,preferred,preview);
        let focused=clients.iter().enumerate().position(|(i,w)|*w==fg && rects[i].is_some());
        INPUT_HOST.store(if focused.is_some(){fg.0 as usize}else{0},Ordering::Relaxed);
        // Enter the foreground band once. IME candidates can now be inserted
        // freely without forcing either overlay to chase GW_HWNDPREV.
        let wanted=[0,1].map(|i|flags&EFFECT!=0 && focused==Some(i));
        for i in 0..2 {
            if wall_front[i] && !wanted[i]{set_order(walls[i],HWND_NOTOPMOST)}
        }
        if let Some(owner)=front {
            if !show || fg!=owner || !target.is_some_and(|i|clients[i]==owner){
                set_order(pal,HWND_NOTOPMOST);
                front=None;
            }
        }
        let blocked=[0,1].map(|i|rects[i].is_some_and(|r|covers(fg,clients[i],r)));
        let occluded=lock && target.is_some_and(|i|blocked[i]);
        let next_paused=blocked[0] as u8 | ((blocked[1] as u8)<<1) | ((occluded as u8)<<2);
        if paused!=next_paused{paused=next_paused;layer.pause(paused)}
        if covered!=occluded{covered=occluded;events::wake()}
        let mut mask=0;
        for i in 0..2 {
            if let Some(r)=rects[i].filter(|_|flags&EFFECT!=0){
                place(walls[i],r,(!wanted[i]).then_some(clients[i]));
                // A newly enabled scene must also sit behind an existing pet.
                if wanted[i] && !wall_front[i] && show && (front==Some(fg) || !lock)
                    && IsWindowVisible(pal).as_bool(){
                    set_order(walls[i],pal);
                }
                if IsWindowVisible(walls[i]).as_bool(){mask|=1<<i}
            }else{hide(walls[i])}
        }
        wall_front=wanted;
        WALLS_VISIBLE.store(mask,Ordering::Relaxed);
        active=rects.iter().any(Option::is_some);
        let Some((index,host))=target.and_then(|i|rects[i].map(|r|(i,r))).filter(|_|show) else{
            ACTIVE.store(0,Ordering::Relaxed);
            if previous.take().is_some(){
                generation=generation.wrapping_add(1);
                let _=tx.send((0,RECT::default(),generation));
                pending=false;
                events::wake();
            }
            if lock{hide(pal)}
            landed=None;continue
        };
        let h=clients[index];
        ACTIVE.store(h.0 as usize,Ordering::Relaxed);
        let switched=previous.map(|p|p.0)!=Some(h);
        if switched {
            badge=None;
            LAST_GENERATING.store(0,Ordering::Relaxed);
            LAST_EDIT.store(0,Ordering::Relaxed);
            generation=generation.wrapping_add(1);
            if lock && last_client.is_some_and(|old|old!=index) && dive.is_none(){
                layer.dive(true);
                dive=Some(now);
            }
            last_client=Some(index);
            landed=None;
            anchor.reset(anchors[index].and_then(|(owner,width,height,point,chip,when):(HWND,i32,i32,motion::Anchor,Option<motion::Badge>,Instant)|{
                if owner==h && width==host.right-host.left && height==host.bottom-host.top &&
                   when.elapsed()<Duration::from_secs(30){badge=chip;Some(point)}else{None}
            }));
            missing_since=None;motion=Motion::default();next_query=now;
            if lock && dive.is_none(){hide(pal)}
        }
        let changed=!switched && previous!=Some((h,host));
        let dragging=moving(h);
        if changed || dragging || switched {fast_until=now+Duration::from_millis(350)}
        if changed || dragging {
            last_move=now;
            // Translation keeps the local anchor valid. Let the window settle
            // before asking Chromium to publish new screen coordinates.
            next_query=if anchor.current.is_some(){now+Duration::from_millis(55)}else{now};
            missing_since=None;anchor.interrupt()
        }
        previous=Some((h,host));
        if let Ok((token,measured,result,stable))=results.try_recv(){
            pending=false;
            if token==generation && stable && measured==host {
                if let Some(layout)=result {
                    let r=layout.frame;
                    let point=(r.left-host.left,r.right-host.left,r.top-host.top);
                    let filtered=anchor.observe(point);
                    if !anchor.pending() {
                        badge=layout.badge.map(|b|motion::Badge{left:b.left-host.left,right:b.right-host.left,
                            top:b.top-host.top,bottom:b.bottom-host.top});
                        anchors[index]=Some((h,host.right-host.left,host.bottom-host.top,filtered,badge,now));
                    }
                    if anchor.pending(){next_query=now+Duration::from_millis(35)}
                    missing_since=None;
                }else{
                    anchor.interrupt();
                    if !dragging && last_move.elapsed()>Duration::from_millis(240) && missing_since.get_or_insert(now).elapsed()>Duration::from_millis(1400){
                        anchor.reset(None);anchors[index]=None;motion=Motion::default();
                    }
                }
            }else{anchor.interrupt()}
        }
        if !pending && now>=next_query && (!dragging || anchor.current.is_none()) {
            pending=tx.send((h.0 as usize,host,generation)).is_ok();
            next_query=now+Duration::from_millis(if covered{1000}
                else if missing_since.is_some_and(|start|start.elapsed()>Duration::from_millis(900)){950}
                else if anchor.current.is_none() || last_move.elapsed()<Duration::from_millis(400){80}
                else if layout_changed || sample.0 {135}else{255});
        }
        if !lock {continue}
        if let Some(point)=anchor.current {
            let mut p=RECT::default();let _=GetWindowRect(pal,&mut p);
            let size=physical_size(h);
            let offset=OFFSETS.lock().unwrap()[index];
            let dpi=GetDpiForWindow(h);
            let base=motion::dock_goal(point,size,DOCK.load(Ordering::Relaxed),offset,dpi);
            let goal=motion::avoid_badge(base,point,size,badge,dpi);
            let pos=motion.step(goal,dt);
            let x=host.left+(pos.0.round() as i32).clamp(0,(host.right-host.left-size).max(0));
            let y=host.top+(pos.1.round() as i32).clamp(0,(host.bottom-host.top-size).max(0));
            if p.left!=x || p.top!=y {fast_until=now+Duration::from_millis(150)}
            // Move only while completely masked. Wait for the native move to
            // reach the destination before revealing the webview content.
            if dive.is_some_and(|start|start.elapsed()<Duration::from_millis(300)){continue}
            if fg==h {front=Some(h)}
            let below=if front==Some(h){None}
                else if flags&EFFECT!=0{Some(walls[index])}else{Some(h)};
            place(pal,RECT{left:x,top:y,right:x+size,bottom:y+size},below);
            if dive.is_some() {
                let waited=landed.get_or_insert(now).elapsed();
                if (waited>=Duration::from_millis(32) && p.left==x && p.top==y) || waited>=Duration::from_millis(200) {
                    layer.dive(false);
                    dive=None;landed=None;
                }
            }
        }else if dive.is_none_or(|start|start.elapsed()>Duration::from_millis(300)){
            hide(pal)
        }
    }
}
unsafe fn moving(h:HWND)->bool{
    let mut info=GUITHREADINFO{cbSize:std::mem::size_of::<GUITHREADINFO>() as u32,..Default::default()};
    let thread=GetWindowThreadProcessId(h,None);
    thread!=0 && GetGUIThreadInfo(thread,&mut info).is_ok() && info.flags.contains(GUI_INMOVESIZE) && info.hwndMoveSize==h
}

fn main(){
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app,_,_|reveal(app)))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .invoke_handler(tauri::generate_handler![animate,feedback,quit,configure,activity])
        .setup(|app|{
            use tauri::{menu::{Menu,MenuItem},tray::{TrayIconBuilder,TrayIconEvent,MouseButton,MouseButtonState}};
            let open=MenuItem::with_id(app,"open","打开设置中心",true,None::<&str>)?;
            let exit=MenuItem::with_id(app,"exit","退出 Kero Pals",true,None::<&str>)?;
            let menu=Menu::with_items(app,&[&open,&exit])?;
            TrayIconBuilder::with_id("kero")
                .icon(app.default_window_icon().expect("bundled icon").clone())
                .tooltip("Kero Pals · 打开设置中心")
                .menu(&menu).show_menu_on_left_click(false)
                .on_menu_event(|app,event|match event.id.as_ref(){
                    "open"=>reveal(app),
                    "exit"=>app.exit(0),
                    _=>{}
                })
                .on_tray_icon_event(|tray,event|{
                    if let TrayIconEvent::Click{button:MouseButton::Left,button_state:MouseButtonState::Up,..}=event{
                        reveal(tray.app_handle());
                    }
                }).build(app)?;
            let (layer,walls,p)=overlay::start(app.handle().clone())?;
            app.manage(layer.clone());
            let effect=layer.clone();
            std::thread::Builder::new().name("kero-caret".into()).spawn(move||unsafe{caret::run(effect)})?;
            let view=app.get_webview_window("main").unwrap();
            let settings=view.hwnd()?.0 as usize;
            std::thread::Builder::new().name("kero-tracker".into()).spawn(move||unsafe{
                track(HWND(p as _),walls.map(|w|HWND(w as _)),HWND(settings as _),view,layer)
            })?;
            Ok(())
        })
        .on_window_event(|w,e|{
            if matches!(e,tauri::WindowEvent::Focused(_) | tauri::WindowEvent::Resized(_)){events::wake()}
            if w.label()=="main" && matches!(e,tauri::WindowEvent::Resized(_)) && w.is_minimized().unwrap_or(false) {
                let _=w.hide();
            }
            if let tauri::WindowEvent::CloseRequested{api,..}=e{
                api.prevent_close();
                if w.label()=="main"{
                    // Keep the companion and wallpaper alive until explicit quit.
                    let _=w.hide();
                }else{reveal(w.app_handle())}
            }
        })
        .run(tauri::generate_context!()).expect("Kero Pals failed to start");
}
