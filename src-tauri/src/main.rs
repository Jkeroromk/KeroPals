#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use std::{sync::atomic::{AtomicU8,Ordering},time::{Duration,Instant}};
mod tap;
mod motion; use motion::Motion; use tauri::{AppHandle, Manager};
use windows::{core::PWSTR, Win32::{
    Foundation::{CloseHandle,RECT,HWND,POINT},
    Graphics::Gdi::ClientToScreen,
    System::{Com::*,Threading::*,Variant::VARIANT},
    UI::{Accessibility::*,WindowsAndMessaging::*}
}};
const SHOW:u8=1;
const LOCK:u8=2;
const EFFECT:u8=4;
static FLAGS:AtomicU8=AtomicU8::new(0);

// Observe edit notifications only. No key codes or input values are requested.
use std::sync::atomic::{AtomicU32,AtomicUsize};
static DOCK:AtomicU8=AtomicU8::new(2);
static OFFSETS:std::sync::Mutex<[[i32;2];2]>=std::sync::Mutex::new([[0;2];2]);
static PREVIEW:AtomicUsize=AtomicUsize::new(usize::MAX);
static WALLS_VISIBLE:AtomicU8=AtomicU8::new(0);
static AVAILABLE:AtomicU8=AtomicU8::new(0);
static PREFERRED:AtomicU8=AtomicU8::new(0);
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
            if sender.as_ref().is_some_and(|el|el.CurrentHasKeyboardFocus().is_ok_and(|x|x.as_bool()))
                && self.0==INPUT_HOST.load(Ordering::Relaxed) && self.0==ACTIVE.load(Ordering::Relaxed) {
                LAST_EDIT.store(GetTickCount(),Ordering::Relaxed);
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
fn center(app:AppHandle){reveal(&app)}
#[tauri::command]
fn quit(app:AppHandle){app.exit(0)}
// Only the floating pet plays real typing. The settings view owns explicit
// previews. Never double-play the two views or sonify AI responses.
#[tauri::command]
fn key_tap(window:tauri::WebviewWindow,right:bool,volume:u8){
    match window.label(){
        "main" => if !window.is_visible().unwrap_or(false){return},
        "pal" => {
            let last=LAST_EDIT.load(Ordering::Relaxed);
            let host=ACTIVE.load(Ordering::Relaxed);
            let generating=LAST_GENERATING.load(Ordering::Relaxed);
            if host==0 || host!=INPUT_HOST.load(Ordering::Relaxed) ||
               !tap::audible(unsafe{GetTickCount()},last,generating) ||
               !window.is_visible().unwrap_or(false){return}
        }
        _=>return,
    }
    tap::play(right,volume);
}
#[tauri::command]
fn configure(visible:bool,locked:bool,effect:bool,dock:u8,calibration:[[i32;2];2],preview:Option<usize>){
    *OFFSETS.lock().unwrap()=calibration;
    PREVIEW.store(preview.unwrap_or(usize::MAX),Ordering::Relaxed);
    DOCK.store(dock.min(2),Ordering::Relaxed);
    FLAGS.store(visible as u8 * SHOW | locked as u8 * LOCK | effect as u8 * EFFECT,Ordering::Relaxed)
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
    if path.ends_with("\\chatgpt.exe"){Some(0)}else if path.ends_with("\\claude.exe"){Some(1)}else{None}
}

unsafe fn composer(ui:&IUIAutomation,h:HWND,host:RECT)->Option<(RECT,IUIAutomationElement)>{
    let root=ui.ElementFromHandle(h).ok()?;
    let cond=ui.CreatePropertyCondition(UIA_ControlTypePropertyId,&VARIANT::from(UIA_EditControlTypeId.0)).ok()?;
    let items=root.FindAll(TreeScope_Descendants,&cond).ok()?;
    let mut best=None;let mut score=0;
    for i in 0..items.Length().ok()? {
        let Ok(el)=items.GetElement(i) else{continue};
        let Ok(mut r)=el.CurrentBoundingRectangle() else{continue};
        if r.right-r.left<150 || r.bottom-r.top<12 || r.top<host.top+50 || r.bottom>host.bottom+8 || r.left<host.left-4 || r.right>host.right+4 {continue}
        let class=el.CurrentClassName().unwrap_or_default().to_string().to_lowercase();
        let rich=class.contains("prosemirror") || class.contains("tiptap") || class.contains("composer");
        if !rich && (r.bottom<host.bottom-(host.bottom-host.top)/3 || r.right-r.left<(host.right-host.left)/3){continue}
        let weight=r.bottom-host.top+if rich{100000}else{0};
        if weight<=score{continue}
        score=weight;
        let parent=ui.ControlViewWalker().and_then(|w| w.GetParentElement(&el)).and_then(|p| p.CurrentBoundingRectangle());
        if let Ok(frame)=parent {
            if (3..=75).contains(&(r.top-frame.top)) && frame.bottom>=r.bottom && frame.bottom-r.bottom<130 && frame.right-frame.left<r.right-r.left+220{
                r=frame;
            }else{r.top-=14}
        }else{r.top-=14}
        best=Some((r,el));
    }
    best
}

// Inspect only compact action buttons next to the editor, never message or edit text.
unsafe fn generating(ui:&IUIAutomation,edit:&IUIAutomationElement)->windows_core::Result<bool>{
    let bounds=edit.CurrentBoundingRectangle()?;
    let walker=ui.ControlViewWalker()?;
    let buttons=ui.CreatePropertyCondition(UIA_ControlTypePropertyId,&VARIANT::from(UIA_ButtonControlTypeId.0))?;
    let mut panel=edit.clone();
    for _ in 0..6 {
        panel=walker.GetParentElement(&panel)?;
        let r=panel.CurrentBoundingRectangle()?;
        if r.top<bounds.top-180 || r.bottom>bounds.bottom+180 || r.right-r.left>bounds.right-bounds.left+350 {break}
        let items=panel.FindAll(TreeScope_Descendants,&buttons)?;
        for i in 0..items.Length()? {
            let b=items.GetElement(i)?;
            let rect=b.CurrentBoundingRectangle()?;
            if rect.right<bounds.right-125 || rect.top<bounds.top-12 || !(12..=96).contains(&(rect.right-rect.left))
                || b.CurrentIsOffscreen()?.as_bool(){continue}
            if matches!(b.CurrentName()?.to_string().trim().to_lowercase().as_str(),
                "stop"|"stop generating"|"stop response"|"stop generating response"|"stop streaming"|
                "stop agent"|"stop generation"|"stop (esc)"|"停止"|"停止生成"|"停止响应"|"停止回复"|"停止回覆"|"停止回應"|"停止输出"){
                return Ok(true)
            }
        }
    }
    Ok(false)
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
type Request=(usize,RECT,u64);
unsafe fn track(pal:HWND,walls:[HWND;2],settings:HWND,view:tauri::WebviewWindow){
    let (tx,rx)=std::sync::mpsc::channel::<Request>();
    let (send,results)=std::sync::mpsc::channel();
    std::thread::spawn(move||{
        let _=CoInitializeEx(None,COINIT_MULTITHREADED);
        let ui:Option<IUIAutomation>=CoCreateInstance(&CUIAutomation,None,CLSCTX_INPROC_SERVER).ok();
        let mut watch:Option<(usize,IUIAutomationElement,IUIAutomationEventHandler)>=None;
        let mut next_probe=Instant::now();
        let mut probe_token=0;
        while let Ok((id,rect,token))=rx.recv(){
            let h=HWND(id as _);
            let found=ui.as_ref().and_then(|u|composer(u,h,rect));
            if let Some(u)=ui.as_ref() {
                if token!=probe_token || Instant::now()>=next_probe {
                    if let Some((_,el))=&found {
                        if generating(u,el).unwrap_or(false) && ACTIVE.load(Ordering::Relaxed)==id {
                            LAST_GENERATING.store(GetTickCount(),Ordering::Relaxed);
                        }
                        probe_token=token;
                        next_probe=Instant::now()+Duration::from_millis(400);
                    }
                }
                let same=match (&watch,&found){
                    (Some((owner,old,_)),Some((_,el))) if *owner==id=>u.CompareElements(old,el).is_ok_and(|v|v.as_bool()),
                    // A single failed lookup need not detach the live editor.
                    (Some((owner,_,_)),None)=>*owner==id,
                    _=>false
                };
                if !same {
                    if let Some((_,old,handler))=watch.take(){
                        let _=u.RemoveAutomationEventHandler(UIA_Text_TextChangedEventId,&old,&handler);
                    }
                    if let Some((_,el))=&found{
                        let handler:IUIAutomationEventHandler=EditSignal(id).into();
                        if u.AddAutomationEventHandler(UIA_Text_TextChangedEventId,el,TreeScope_Element,None,&handler).is_ok(){
                            watch=Some((id,el.clone(),handler));
                        }
                    }
                }
            }
            let result=found.map(|(r,_)|r);
            // A UIA read can straddle a move. Discard that measurement.
            let stable=geometry(h)==Some(rect);
            if send.send((token,rect,result,stable)).is_err(){break}
        }
    });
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
    loop{
        std::thread::sleep(Duration::from_millis(if active {12}else{48}));
        let dt=now.elapsed().as_secs_f64();now=Instant::now();
        let flags=FLAGS.load(Ordering::Relaxed);
        let lock=flags&LOCK!=0;
        let show=flags&SHOW!=0;
        if !show {hide(pal)}
        if !lock && show && (last_flags&LOCK!=0 || last_flags&SHOW==0){
            let mut work=RECT::default();let mut p=RECT::default();
            let _=GetWindowRect(pal,&mut p);
            if SystemParametersInfoW(SPI_GETWORKAREA,0,Some((&mut work as *mut RECT).cast()),SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)).is_ok(){
                place(pal,RECT{left:work.right-24-(p.right-p.left),top:work.bottom-10-(p.bottom-p.top),right:work.right-24,bottom:work.bottom-10},None)
            }
        }
        if (flags^last_flags)&(LOCK|SHOW)!=0 {
            previous=None;dive=None;landed=None;last_client=None;
            let _=view.eval("document.documentElement.classList.remove('below-edge')");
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
        if now>=scan || fg!=foreground {
            foreground=fg;
            scan=now+Duration::from_millis(1000);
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
            if lock{hide(pal)}previous=None;landed=None;continue
        };
        let h=clients[index];
        ACTIVE.store(h.0 as usize,Ordering::Relaxed);
        let switched=previous.map(|p|p.0)!=Some(h);
        if switched {
            LAST_GENERATING.store(0,Ordering::Relaxed);
            LAST_EDIT.store(0,Ordering::Relaxed);
            generation=generation.wrapping_add(1);
            if lock && last_client.is_some_and(|old|old!=index) && dive.is_none(){
                let _=view.eval("document.documentElement.classList.add('below-edge')");
                dive=Some(now);
            }
            last_client=Some(index);
            landed=None;
            anchor.reset(anchors[index].and_then(|(owner,width,height,point,when):(HWND,i32,i32,(i32,i32,i32),Instant)|{
                (owner==h && width==host.right-host.left && height==host.bottom-host.top &&
                 when.elapsed()<Duration::from_secs(30)).then_some(point)
            }));
            missing_since=None;motion=Motion::default();next_query=now;
            if lock && dive.is_none(){hide(pal)}
        }
        let changed=!switched && previous!=Some((h,host));
        let dragging=moving(h);
        if changed || dragging {last_move=now; next_query=now;missing_since=None;anchor.interrupt()}
        previous=Some((h,host));
        if let Ok((token,measured,result,stable))=results.try_recv(){
            pending=false;
            if token==generation && stable && measured==host {
                if let Some(r)=result {
                    let point=(r.left-host.left,r.right-host.left,r.top-host.top);
                    if anchor.observe(point)==point {
                        anchors[index]=Some((h,host.right-host.left,host.bottom-host.top,point,now));
                    }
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
            next_query=now+Duration::from_millis(if last_move.elapsed()<Duration::from_millis(400){65}else{125});
        }
        if !lock {continue}
        if let Some(point)=anchor.current {
            let mut p=RECT::default();let _=GetWindowRect(pal,&mut p);
            let size=p.right-p.left;
            let offset=OFFSETS.lock().unwrap()[index];
            let goal=motion::dock_goal(point,size,DOCK.load(Ordering::Relaxed),offset,GetDpiForWindow(h));
            let pos=motion.step(goal,dt);
            let x=host.left+(pos.0.round() as i32).clamp(0,(host.right-host.left-size).max(0));
            let y=host.top+(pos.1.round() as i32).clamp(0,(host.bottom-host.top-size).max(0));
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
                    let _=view.eval("document.documentElement.classList.remove('below-edge')");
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
        .invoke_handler(tauri::generate_handler![center,quit,configure,activity,key_tap])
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
            let pal=app.get_webview_window("pal").unwrap();
            let wall=app.get_webview_window("wall").unwrap();
            let claude=app.get_webview_window("wall-claude").unwrap();
            wall.set_ignore_cursor_events(true)?;
            claude.set_ignore_cursor_events(true)?;
            let p=pal.hwnd()?.0 as usize;let w=wall.hwnd()?.0 as usize;
            let c=claude.hwnd()?.0 as usize;
            let settings=app.get_webview_window("main").unwrap().hwnd()?.0 as usize;
            std::thread::spawn(move||unsafe{track(HWND(p as _),[HWND(w as _),HWND(c as _)],HWND(settings as _),pal)});
            Ok(())
        })
        .on_window_event(|w,e|{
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
