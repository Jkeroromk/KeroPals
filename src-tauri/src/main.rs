#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use tauri::{AppHandle, Manager, WebviewWindow};

fn reveal(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

#[tauri::command]
fn center(app: AppHandle) { reveal(&app); }

#[tauri::command]
fn quit(app: AppHandle) { app.exit(0); }

#[tauri::command]
fn companion(app: AppHandle, visible: bool, reset: bool) -> Result<(), String> {
    let w = app.get_webview_window("pal").ok_or("伙伴窗口不可用")?;
    if reset {
        if let Ok(Some(m)) = w.primary_monitor() {
            let area = m.work_area();
            let side = w.outer_size().map_err(|e|e.to_string())?.width as i32;
            w.set_position(tauri::PhysicalPosition::new(
                area.position.x + area.size.width as i32 - side - 24,
                area.position.y + area.size.height as i32 - side - 10
            )).map_err(|e|e.to_string())?;
        }
    }
    (if visible {w.show()} else {w.hide()}).map_err(|e|e.to_string())
}

#[cfg(windows)]
fn attach(w: &WebviewWindow) -> Result<(), String> {
    use windows_sys::Win32::{Foundation::*, UI::WindowsAndMessaging::*};
    use std::ptr::null_mut;
    unsafe fn find(parent: HWND, after: HWND, class: &str) -> HWND {
        let name: Vec<u16> = class.encode_utf16().chain([0]).collect();
        FindWindowExW(parent, after, name.as_ptr(), std::ptr::null())
    }
    unsafe {
        let nil = null_mut();
        let prog = find(nil,nil,"Progman");
        if prog.is_null() { return Err("找不到 Windows 桌面".into()); }
        SendMessageTimeoutW(prog,0x052c,0xd,1,SMTO_ABORTIFHUNG,1500,null_mut());
        // Explorer hosts icons and wallpaper on separate surfaces.
        let mut worker = find(prog,nil,"WorkerW");
        if worker.is_null() {
            let mut top = find(nil,nil,"WorkerW");
            while !top.is_null() {
                if !find(top,nil,"SHELLDLL_DefView").is_null() {
                    worker = find(nil,top,"WorkerW");
                    break;
                }
                top = find(nil,top,"WorkerW");
            }
            if worker.is_null() && !find(prog,nil,"SHELLDLL_DefView").is_null() {
                worker = find(nil,prog,"WorkerW");
            }
        }
        if worker.is_null() || !find(worker,nil,"SHELLDLL_DefView").is_null() {
            return Err("此桌面布局不支持动态壁纸".into());
        }
        let hwnd = w.hwnd().map_err(|e|e.to_string())?.0 as HWND;
        let mut rect: RECT = std::mem::zeroed();
        if GetClientRect(worker,&mut rect)==0 || rect.right<=0 || rect.bottom<=0 {
            return Err("无法获取桌面尺寸".into());
        }
        let style = GetWindowLongW(hwnd,GWL_STYLE) as u32;
        SetWindowLongW(hwnd,GWL_STYLE,((style & !WS_POPUP)|WS_CHILD) as i32);
        SetParent(hwnd,worker);
        if GetParent(hwnd)!=worker || SetWindowPos(hwnd,HWND_TOP,0,0,rect.right,rect.bottom,SWP_NOACTIVATE|SWP_FRAMECHANGED)==0 {
            return Err("无法嵌入桌面，请重启资源管理器后重试".into());
        }
    }
    Ok(())
}

#[tauri::command]
async fn wallpaper(app: AppHandle, enabled: bool) -> Result<(), String> {
    if let Some(w)=app.get_webview_window("wall") {
        if !enabled {w.destroy().map_err(|e|e.to_string())?;}
        return Ok(());
    }
    if !enabled {return Ok(());}
    #[cfg(not(windows))]
    return Err("仅支持 Windows".into());
    #[cfg(windows)] {
        let w = tauri::WebviewWindowBuilder::new(&app,"wall",tauri::WebviewUrl::App("index.html?wall".into()))
            .visible(false).decorations(false).skip_taskbar(true).focused(false).build().map_err(|e|e.to_string())?;
        let result = attach(&w).and_then(|_|w.show().map_err(|e|e.to_string()));
        if result.is_err(){let _ = w.destroy();}
        result
    }
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app,_,_|reveal(app)))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .invoke_handler(tauri::generate_handler![center,quit,companion,wallpaper])
        .on_window_event(|w,e| {
            if let tauri::WindowEvent::CloseRequested{api,..}=e {
                if w.label()=="main" { w.app_handle().exit(0); }
                else {api.prevent_close(); reveal(w.app_handle());}
            }
        })
        .run(tauri::generate_context!()).expect("Kero Pals failed to start");
}
