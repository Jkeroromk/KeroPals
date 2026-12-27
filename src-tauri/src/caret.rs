//! Independent of the pet, wallpaper and AI response animation.
//! One MTA worker owns the active editor subscription. UIA callbacks only
//! queue a timestamp and generation, never the sender's value or a key code.
use super::{geometry,hide,input_popup,place,process_path,tap,input_policy as policy,GetDpiForWindow,GetLastInputInfo,GetTickCount,LastInput};
use std::{sync::{atomic::{AtomicU8,Ordering},mpsc::{sync_channel,SyncSender}},time::{Duration,Instant}};
use windows::{core::BOOL,Win32::{
    Foundation::{HWND,POINT,RECT},
    Graphics::Gdi::ClientToScreen,
    System::{Com::*,Ole::{SafeArrayDestroy,SafeArrayGetDim,SafeArrayGetElemsize,SafeArrayGetElement,SafeArrayGetLBound,SafeArrayGetUBound}},
    UI::{Accessibility::*,WindowsAndMessaging::*}
}};

const LIGHT:u8=4;
static OPTIONS:AtomicU8=AtomicU8::new(0);
pub fn configure(visual:bool,volume:u8){
    OPTIONS.store((visual as u8)*LIGHT | volume.min(3),Ordering::Relaxed)
}

type Signal=(u64,Instant);
#[windows_core::implement(IUIAutomationEventHandler)]
struct Edited(u64,SyncSender<Signal>);
impl IUIAutomationEventHandler_Impl for Edited_Impl {
    fn HandleAutomationEvent(&self,_:windows_core::Ref<IUIAutomationElement>,_:UIA_EVENT_ID)->windows_core::Result<()>{
        let _=self.1.try_send((self.0,Instant::now()));
        Ok(())
    }
}

unsafe fn editor_rect(el:&IUIAutomationElement,host:RECT)->Option<RECT>{
    if !el.CurrentHasKeyboardFocus().ok()?.as_bool() || el.CurrentIsPassword().ok()?.as_bool()
        || el.CurrentIsOffscreen().ok()?.as_bool(){return None}
    let control=el.CurrentControlType().ok()?;
    if control!=UIA_EditControlTypeId && control!=UIA_DocumentControlTypeId {return None}
    let r=el.CurrentBoundingRectangle().ok()?;
    if r.left<host.left-6 || r.right>host.right+6 || r.top<host.top+28 || r.bottom>host.bottom+8{return None}
    let class=el.CurrentClassName().unwrap_or_default().to_string();
    let id=el.CurrentAutomationId().unwrap_or_default().to_string();
    policy::is_composer(&class,&id,control==UIA_EditControlTypeId,r.right-r.left,r.bottom-r.top,
        host.right-host.left,host.bottom-host.top,r.bottom-host.top).then_some(r)
}

unsafe fn bounds(range:&IUIAutomationTextRange)->Option<[f64;4]>{
    let a=range.GetBoundingRectangles().ok()?;
    if a.is_null(){return None}
    let result=(||{
        if SafeArrayGetDim(a)!=1 || SafeArrayGetElemsize(a)!=8{return None}
        let lo=SafeArrayGetLBound(a,1).ok()?;
        if SafeArrayGetUBound(a,1).ok()?.checked_sub(lo)?!=3{return None}
        let mut rect=[0f64;4];
        for (i,value) in rect.iter_mut().enumerate(){
            SafeArrayGetElement(a,&(lo+i as i32),(value as *mut f64).cast()).ok()?;
        }
        Some(rect)
    })();
    let _=SafeArrayDestroy(a);
    result
}

unsafe fn insertion(el:&IUIAutomationElement)->Option<IUIAutomationTextRange>{
    if let Ok(pat)=el.GetCurrentPatternAs::<IUIAutomationTextPattern2>(UIA_TextPattern2Id){
        let mut active=BOOL::default();
        if let Ok(range)=pat.GetCaretRange(&mut active){
            if active.as_bool(){return Some(range)}
        }
    }
    let list=el.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId).ok()?.GetSelection().ok()?;
    if list.Length().ok()?!=1{return None}
    let range=list.GetElement(0).ok()?;
    (range.CompareEndpoints(TextPatternRangeEndpoint_Start,&range,TextPatternRangeEndpoint_End).ok()?==0).then_some(range)
}

unsafe fn uia_caret(el:&IUIAutomationElement)->Option<(i32,i32)>{
    let range=insertion(el)?;
    if let Some(p)=bounds(&range).and_then(|r|policy::edge(r,false)){return Some(p)}
    // Empty ranges often have no bounds in Chromium. Only move a private
    // copy of the UIA range. Never change the user's selection or read text.
    for (end,by) in [(TextPatternRangeEndpoint_End,1),(TextPatternRangeEndpoint_Start,-1)]{
        let probe=range.Clone().ok()?;
        if probe.MoveEndpointByUnit(end,TextUnit_Character,by).ok()==Some(by){
            if let Some(point)=bounds(&probe).and_then(|r|policy::edge(r,by<0)){return Some(point)}
        }
    }
    None
}

unsafe fn system_caret(owner:HWND)->Option<(i32,i32)>{
    let thread=GetWindowThreadProcessId(owner,None);
    let mut info=GUITHREADINFO{cbSize:std::mem::size_of::<GUITHREADINFO>() as u32,..Default::default()};
    if thread==0 || GetGUIThreadInfo(thread,&mut info).is_err() || info.hwndCaret.0.is_null(){return None}
    let r=info.rcCaret;
    if r.bottom<=r.top{return None}
    let mut p=POINT{x:r.left,y:(r.top+r.bottom)/2};
    ClientToScreen(info.hwndCaret,&mut p).as_bool().then_some((p.x,p.y))
}

unsafe fn anchor(el:&IUIAutomationElement,owner:HWND,r:RECT)->Option<(i32,i32)>{
    let inside=|&(x,y):&(i32,i32)|x>=r.left-4 && x<=r.right+4 && y>=r.top-4 && y<=r.bottom+4;
    uia_caret(el).filter(inside).or_else(||system_caret(owner).filter(inside))
}

struct Watch{
    owner:HWND,
    editor:IUIAutomationElement,
    handler:IUIAutomationEventHandler,
    token:u64
}
unsafe fn detach(ui:&IUIAutomation,watch:&mut Option<Watch>){
    if let Some(w)=watch.take(){
        let _=ui.RemoveAutomationEventHandler(UIA_Text_TextChangedEventId,&w.editor,&w.handler);
    }
}

pub unsafe fn run(layer:HWND,view:tauri::WebviewWindow){
    let _=CoInitializeEx(None,COINIT_MULTITHREADED);
    let Ok(ui):windows_core::Result<IUIAutomation>=CoCreateInstance(&CUIAutomation,None,CLSCTX_INPROC_SERVER) else{return};
    let (tx,rx)=sync_channel::<Signal>(1);
    let mut watch:Option<Watch>=None;
    let mut current=HWND::default();
    let mut owner=HWND::default();
    let mut next_check=Instant::now();
    let mut generation=0;
    let mut gate=policy::Gate::default();
    let mut shown:Option<(Instant,RECT,RECT)>=None;
    let mut alternate=false;
    let mut enabled=false;
    let mut null_since=Instant::now();
    loop{
        let timeout=if shown.is_some(){20}else if owner.0.is_null(){75}else{50};
        let event=rx.recv_timeout(Duration::from_millis(timeout)).ok();
        let now=Instant::now();
        let options=OPTIONS.load(Ordering::Relaxed);
        let fg=GetForegroundWindow();
        let changed=fg!=current || enabled!=(options!=0);
        if changed {null_since=now;current=fg;enabled=options!=0}
        if !enabled {owner=HWND::default()}
        else if fg.0.is_null(){
            // A short gap as the IME opens must not tear down the subscription.
            if !super::motion::keep_input_owner(!owner.0.is_null(),false,true,null_since.elapsed().as_millis()){
                owner=HWND::default();
            }
        }else if changed && fg!=owner && (owner.0.is_null() || !input_popup(fg)){
            owner=if process_path(fg).is_some_and(|p|policy::supported(&p)){fg}else{HWND::default()};
        }
        let host=geometry(owner);
        if watch.as_ref().is_some_and(|w|w.owner!=owner || host.is_none()){
            detach(&ui,&mut watch);
            next_check=now;
        }
        if shown.is_some_and(|(when,rect,_)|options&LIGHT==0 || watch.is_none() || host!=Some(rect)
            || when.elapsed()>Duration::from_millis(485)){
            hide(layer);
            let _=view.eval("window.keroCaret?.()");
            shown=None;
        }
        let Some(host)=host else{continue};
        if fg==owner && now>=next_check{
            next_check=now+Duration::from_millis(85);
            let focused=ui.GetFocusedElement().ok().filter(|e|editor_rect(e,host).is_some());
            let same=match (&watch,&focused){
                (Some(w),Some(f))=>ui.CompareElements(&w.editor,f).is_ok_and(|v|v.as_bool()),
                _=>false
            };
            if !same{
                detach(&ui,&mut watch);
                if shown.take().is_some(){hide(layer);let _=view.eval("window.keroCaret?.()");}
                if GetForegroundWindow()!=owner{continue}
                if let Some(editor)=focused{
                    generation+=1;
                    let handler:IUIAutomationEventHandler=Edited(generation,tx.clone()).into();
                    if ui.AddAutomationEventHandler(UIA_Text_TextChangedEventId,&editor,TreeScope_Element,None,&handler).is_ok(){
                        watch=Some(Watch{owner,editor,handler,token:generation});
                        gate=policy::Gate::default();
                    }
                }
            }
        }
        let (Some((token,at)),Some(w))=(event,&watch) else{continue};
        if fg.0.is_null() || token!=w.token || at.elapsed()>Duration::from_millis(160){continue}
        let Some(r)=editor_rect(&w.editor,host) else{continue};
        let mut input=LastInput{size:8,time:0};
        if GetLastInputInfo(&mut input)==0 || !gate.accept(GetTickCount(),input.time){continue}
        if GetForegroundWindow()!=fg || options!=OPTIONS.load(Ordering::Relaxed){continue}
        if options&3!=0{
            alternate=!alternate;
            tap::play(alternate,options&3);
        }
        if options&LIGHT==0{continue}
        let mut rect=r;
        let point=anchor(&w.editor,owner,r).or_else(||{
            // Some renderers publish the text change just before the caret.
            // Retry geometry once without generating another tap.
            std::thread::sleep(Duration::from_millis(16));
            if GetForegroundWindow()!=fg{return None}
            rect=editor_rect(&w.editor,host)?;
            anchor(&w.editor,owner,rect)
        });
        let Some((x,y))=point else{continue};
        let r=rect;
        if GetForegroundWindow()!=fg || geometry(owner)!=Some(host) || at.elapsed()>Duration::from_millis(200)
            || OPTIONS.load(Ordering::Relaxed)&LIGHT==0{continue}
        let pad=(GetDpiForWindow(owner).max(96)/2) as i32;
        let area=RECT{left:(r.left-pad).max(host.left),right:(r.right+pad).min(host.right),
            top:(r.top-pad).max(host.top),bottom:(r.bottom+pad/2).min(host.bottom)};
        let nx=(x-area.left) as f64/(area.right-area.left) as f64;
        let ny=(y-area.top) as f64/(area.bottom-area.top) as f64;
        if shown.is_some_and(|(_,_,old)|old!=area){let _=view.eval("window.keroCaret?.()");}
        place(layer,area,None);
        let _=view.eval(format!("window.keroCaret?.({nx},{ny})"));
        shown=Some((Instant::now(),host,area));
    }
}
