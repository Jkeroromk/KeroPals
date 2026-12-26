#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use std::{sync::atomic::{AtomicU8,Ordering},time::{Duration,Instant}};
mod motion; use motion::{Motion,Point}; use tauri::{AppHandle, Manager};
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
static LAST_EDIT:AtomicU32=AtomicU32::new(0);
static ACTIVE:AtomicUsize=AtomicUsize::new(0);
#[repr(C)]
struct LastInput { size:u32, time:u32 }
#[link(name="user32")]
extern "system" {fn GetLastInputInfo(data:*mut LastInput)->i32;}
#[link(name="kernel32")]
extern "system" {fn GetTickCount()->u32;}

#[windows_core::implement(IUIAutomationEventHandler)]
struct EditSignal(usize);
impl IUIAutomationEventHandler_Impl for EditSignal_Impl {
    fn HandleAutomationEvent(&self,sender:windows_core::Ref<IUIAutomationElement>,_:UIA_EVENT_ID)->windows_core::Result<()> {
        unsafe {
            if self.0==GetForegroundWindow().0 as usize && sender.as_ref().is_some_and(|el|el.CurrentHasKeyboardFocus().is_ok_and(|x|x.as_bool())) {
                LAST_EDIT.store(GetTickCount(),Ordering::Relaxed);
            }
        }
        Ok(())
    }
}
#[tauri::command]
fn activity()->(bool,u32) {
    unsafe{
        let now=GetTickCount();
        let mut input=LastInput{size:8,time:now};
        GetLastInputInfo(&mut input);
        let last=LAST_EDIT.load(Ordering::Relaxed);
        let focused=ACTIVE.load(Ordering::Relaxed);
        (focused!=0 && focused==GetForegroundWindow().0 as usize && last!=0 && now.wrapping_sub(last)<2600,now.wrapping_sub(input.time))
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
#[tauri::command]
fn configure(visible:bool,locked:bool,effect:bool,dock:u8){
    DOCK.store(dock.min(2),Ordering::Relaxed);
    FLAGS.store(visible as u8 * SHOW | locked as u8 * LOCK | effect as u8 * EFFECT,Ordering::Relaxed)
}

// Restrict geometry queries to foreground desktop clients. Never request Name, Value or Text.
unsafe fn client(h:HWND)->Option<RECT>{
    if h.0.is_null() || IsIconic(h).as_bool() || !IsWindowVisible(h).as_bool(){return None}
    let mut pid=0;
    GetWindowThreadProcessId(h,Some(&mut pid));
    let p=OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION,false,pid).ok()?;
    let mut buf=[0u16;1024];let mut n=buf.len() as u32;
    let result=QueryFullProcessImageNameW(p,PROCESS_NAME_WIN32,PWSTR(buf.as_mut_ptr()),&mut n);
    let _=CloseHandle(p);result.ok()?;
    let path=String::from_utf16_lossy(&buf[..n as usize]).to_ascii_lowercase();
    if !path.ends_with("\\chatgpt.exe") && !path.ends_with("\\claude.exe"){return None}
    let mut rect=RECT::default();GetClientRect(h,&mut rect).ok()?;
    let mut origin=POINT::default();
    if !ClientToScreen(h,&mut origin).as_bool() || rect.right<310 || rect.bottom<250{return None}
    Some(RECT{left:origin.x,top:origin.y,right:origin.x+rect.right,bottom:origin.y+rect.bottom})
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

unsafe fn hide(h:HWND){
    if IsWindowVisible(h).as_bool(){let _=ShowWindowAsync(h,SW_HIDE);}
}
unsafe fn place(h:HWND,r:RECT){
    let mut old=RECT::default();
    if GetWindowRect(h,&mut old).is_ok() && old==r && IsWindowVisible(h).as_bool(){return}
    let _=SetWindowPos(h,Some(HWND_TOPMOST),r.left,r.top,r.right-r.left,r.bottom-r.top,
        SWP_NOACTIVATE|SWP_SHOWWINDOW|SWP_ASYNCWINDOWPOS|SWP_NOZORDER);
}
// Run potentially blocking accessibility calls separately from window placement.
type Request=(usize,RECT,u64);
unsafe fn track(pal:HWND,wall:HWND){
    let (tx,rx)=std::sync::mpsc::channel::<Request>();
    let (send,results)=std::sync::mpsc::channel();
    std::thread::spawn(move||{
        let _=CoInitializeEx(None,COINIT_MULTITHREADED);
        let ui:Option<IUIAutomation>=CoCreateInstance(&CUIAutomation,None,CLSCTX_INPROC_SERVER).ok();
        let mut watch:Option<(usize,IUIAutomationElement,IUIAutomationEventHandler)>=None;
        while let Ok((id,rect,token))=rx.recv(){
            let h=HWND(id as _);
            let found=ui.as_ref().and_then(|u|composer(u,h,rect));
            if let Some(u)=ui.as_ref() {
                let same=match (&watch,&found){
                    (Some((owner,old,_)),Some((_,el))) if *owner==id=>u.CompareElements(old,el).is_ok_and(|v|v.as_bool()),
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
            let stable=client(h)==Some(rect);
            if send.send((token,rect,result,stable)).is_err(){break}
        }
    });
    let mut previous:Option<(HWND,RECT)>=None;
    let mut generation=0u64;
    let mut pending=false;
    let mut last_flags=0;
    let mut anchor:Option<(i32,i32,i32)>=None;
    let mut motion=Motion::default();
    let mut now=Instant::now();
    let mut next_query=now;
    let mut missing_since=None;
    let mut cached=None;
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
                place(pal,RECT{left:work.right-24-(p.right-p.left),top:work.bottom-10-(p.bottom-p.top),right:work.right-24,bottom:work.bottom-10})
            }
        }
        if (flags^last_flags)&(LOCK|SHOW)!=0 {previous=None}
        last_flags=flags;
        let mut h=GetForegroundWindow();
        if let Some((old,_))=previous {
            if (h.0.is_null() || h==pal || h==wall) && moving(old){h=old}
        }
        let target=if show||flags&EFFECT!=0 {client(h)}else{None};
        let Some(host)=target else{
            ACTIVE.store(0,Ordering::Relaxed);
            if let (Some((old,_)),Some(point))=(previous,anchor) {
                cached=Some((old,point,now));
            }
            hide(wall);if lock{hide(pal)}previous=None;active=false;continue
        };
        active=true;
        ACTIVE.store(h.0 as usize,Ordering::Relaxed);
        let switched=previous.map(|p|p.0)!=Some(h);
        if switched {
            generation=generation.wrapping_add(1);
            anchor=cached.take().and_then(|(old,point,when)|
                (old==h && when.elapsed()<Duration::from_secs(15)).then_some(point));
            missing_since=None;motion=Motion::default();next_query=now;
            if lock && anchor.is_none(){hide(pal)}
        }
        let changed=!switched && previous!=Some((h,host));
        let dragging=moving(h);
        if changed || dragging {last_move=now; next_query=now;missing_since=None}
        previous=Some((h,host));
        if flags&EFFECT!=0{place(wall,host)}else{hide(wall)}
        if !show {continue}
        if let Ok((token,measured,result,stable))=results.try_recv(){
            pending=false;
            if token==generation && stable && measured==host {
                if let Some(r)=result {
                    anchor=Some((r.left-host.left,r.right-host.left,r.top-host.top));
                    missing_since=None;
                }else if !dragging && last_move.elapsed()>Duration::from_millis(240) && missing_since.get_or_insert(now).elapsed()>Duration::from_millis(1400){
                    anchor=None;motion=Motion::default();
                }
            }
        }
        if !pending && now>=next_query && (!dragging || anchor.is_none()) {
            pending=tx.send((h.0 as usize,host,generation)).is_ok();
            next_query=now+Duration::from_millis(if last_move.elapsed()<Duration::from_millis(400){65}else{125});
        }
        if !lock {continue}
        if let Some((left,right,top))=anchor {
            let mut p=RECT::default();let _=GetWindowRect(pal,&mut p);
            let size=p.right-p.left;
            let goal=Point(motion::dock_x(left,right,size,DOCK.load(Ordering::Relaxed)) as f64,(top-size*80/100) as f64);
            let pos=motion.step(goal,dt);
            let x=host.left+(pos.0.round() as i32).clamp(0,(host.right-host.left-size).max(0));
            let y=host.top+(pos.1.round() as i32).clamp(0,(host.bottom-host.top-size).max(0));
            place(pal,RECT{left:x,top:y,right:x+size,bottom:y+size});
        }else{hide(pal)}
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
        .invoke_handler(tauri::generate_handler![center,quit,configure,activity])
        .setup(|app|{
            let pal=app.get_webview_window("pal").unwrap();
            let wall=app.get_webview_window("wall").unwrap();
            wall.set_ignore_cursor_events(true)?;
            let p=pal.hwnd()?.0 as usize;let w=wall.hwnd()?.0 as usize;
            std::thread::spawn(move||unsafe{track(HWND(p as _),HWND(w as _))});
            Ok(())
        })
        .on_window_event(|w,e|{
            if let tauri::WindowEvent::CloseRequested{api,..}=e{
                if w.label()=="main"{w.app_handle().exit(0)}
                else{api.prevent_close();reveal(w.app_handle())}
            }
        })
        .run(tauri::generate_context!()).expect("Kero Pals failed to start");
}
