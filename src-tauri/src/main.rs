#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use std::{sync::atomic::{AtomicU8,Ordering},time::{Duration,Instant}};
use tauri::{AppHandle, Manager};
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
fn configure(visible:bool,locked:bool,effect:bool){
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

unsafe fn composer(ui:&IUIAutomation,h:HWND,host:RECT)->Option<RECT>{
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
        best=Some(r);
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
        SWP_NOACTIVATE|SWP_SHOWWINDOW|SWP_ASYNCWINDOWPOS);
}
unsafe fn track(pal:HWND,wall:HWND){
    let _=CoInitializeEx(None,COINIT_MULTITHREADED);
    let ui:Option<IUIAutomation>=CoCreateInstance(&CUIAutomation,None,CLSCTX_INPROC_SERVER).ok();
    let mut previous=None;
    let mut anchor=None;
    let mut checked=Instant::now();
    let mut last_flags=0;
    loop{
        std::thread::sleep(Duration::from_millis(85));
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
        last_flags=flags;
        let h=GetForegroundWindow();
        let target=if (show&&lock)||flags&EFFECT!=0 {client(h)}else{None};
        let Some(host)=target else{
            hide(wall);if lock{hide(pal)}previous=None;continue
        };
        if flags&EFFECT!=0{place(wall,host)}else{hide(wall)}
        if !lock || !show {previous=None;continue}
        let changed=previous!=Some((h,host));
        if changed || checked.elapsed()>Duration::from_millis(650){
            if changed{hide(pal)}
            anchor=ui.as_ref().and_then(|u|composer(u,h,host));
            previous=Some((h,host));checked=Instant::now();
        }
        if h!=GetForegroundWindow(){hide(wall);hide(pal);previous=None;continue}
        if let Some(r)=anchor {
            let mut p=RECT::default();let _=GetWindowRect(pal,&mut p);
            let size=p.right-p.left;
            let x=(r.right-size-24).max(host.left);
            let y=r.top-size*80/100;
            if y>=host.top{place(pal,RECT{left:x,top:y,right:x+size,bottom:y+size});continue}
        }
        hide(pal)
    }
}
fn main(){
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app,_,_|reveal(app)))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .invoke_handler(tauri::generate_handler![center,quit,configure])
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
