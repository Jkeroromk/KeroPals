// Geometry, routing and de-duplication only. No key values or text.
pub fn supported(path:&str)->bool {
    // process_path normalizes case. The Store version of Codex ships as ChatGPT.exe.
    let mut parts=path.rsplit('\\');
    match parts.next() {
        Some("claude.exe"|"codex.exe") => true,
        Some("chatgpt.exe") => parts.next()==Some("app")
            && parts.next().is_some_and(|package|package.starts_with("openai.codex_")),
        _ => false,
    }
}

pub fn is_composer(class:&str, id:&str, edit:bool, width:i32, height:i32, host_width:i32, host_height:i32, bottom:i32)->bool {
    let tags=format!("{class} {id}").to_ascii_lowercase();
    if width<150 || height<12 || ["search","password","terminal","xterm","monaco","find-input","filter","address-bar"]
        .iter().any(|tag|tags.contains(tag)){return false}
    let rich=["prosemirror","tiptap","composer","prompt-textarea","chat-input","chatinput","message-input"]
        .iter().any(|tag|tags.contains(tag));
    rich || (edit && bottom>=host_height*2/3 && width>=host_width/3)
}

#[derive(Default)]
pub struct Gate { previous:Option<(u32,u32)> }
impl Gate {
    pub fn accept(&mut self,now:u32,input:u32)->bool {
        // Multiple UIA events often describe one IME update.
        if now.wrapping_sub(input)>350 {return false}
        if let Some((prev,time))=self.previous {
            if prev==input || now.wrapping_sub(time)<32 {return false}
        }
        self.previous=Some((input,now));
        true
    }
}

// Anchor to the next glyph's leading edge, or the previous glyph's
// trailing edge at end-of-line. The coordinates are physical screen pixels.
pub fn edge([x,y,w,h]:[f64;4],trailing:bool)->Option<(i32,i32)> {
    if ![x,y,w,h].iter().all(|n|n.is_finite()) || !(0.0..=256.0).contains(&w)
        || !(3.0..=256.0).contains(&h) {return None}
    Some(((x+if trailing {w}else{0.0}).round() as i32,(y+h*0.48).round() as i32))
}

#[test]
fn only_desktop_chat_editors(){
    assert!(supported(r"c:\program files\codex\codex.exe"));
    assert!(supported(r"d:\claude.exe"));
    assert!(supported(r"c:\program files\windowsapps\openai.codex_26.1218.6710.0_x64__2p2nqsd0c76g0\app\chatgpt.exe"));
    assert!(!supported(r"c:\program files\windowsapps\openai.chatgpt_1.0\app\chatgpt.exe"));
    for other in ["chatgpt.exe","kero-pals.exe","chrome.exe","mycodex.exe"]{assert!(!supported(other))}
    assert!(is_composer("ProseMirror","",true,550,25,1100,850,400));
    assert!(is_composer("","chat-input",false,550,30,1100,850,720));
    for other in ["search","xterm-helper-textarea","monaco-editor","filter"]{
        assert!(!is_composer(other,"",true,660,30,1100,850,800))
    }
    assert!(!is_composer("","",true,300,30,1100,850,120));
    assert!(!is_composer("","",false,1100,850,1100,850,850));
}
#[test]
fn coalesce_ime_events_and_drop_delayed_replays(){
    let mut gate=Gate::default();
    assert!(gate.accept(140,120));
    assert!(!gate.accept(160,135));
    assert!(!gate.accept(220,120));
    assert!(gate.accept(230,209));
    assert!(!gate.accept(800,350));
    assert!(Gate::default().accept(11,u32::MAX-8));
}
#[test]
fn screen_edges_support_negative_monitor_origins_and_new_lines(){
    assert_eq!(edge([-1360.,240.,12.,20.],true),Some((-1348,250)));
    assert_eq!(edge([330.,270.,9.,20.],false),Some((330,280)));
    assert_eq!(edge([330.,270.,0.,20.],false),Some((330,280)));
    assert!(edge([0.,0.,0.,0.],false).is_none());
    assert!(edge([0.,0.,f64::NAN,15.],true).is_none());
}
