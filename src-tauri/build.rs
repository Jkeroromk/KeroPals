use std::{env, path::PathBuf};

fn main() {
    // Some MinGW GCC distributions append default-manifest.o even when the
    // executable already provides RT_MANIFEST #1. Keep the app's combined
    // manifest without changing the toolchain or the other PE resources.
    if env::var("TARGET").unwrap().ends_with("-pc-windows-gnu") {
        let script = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap())
            .join("windows-gnu.ld");
        println!("cargo:rerun-if-changed=windows-gnu.ld");
        println!("cargo:rustc-link-arg=-T{}", script.display());
    }
    println!("cargo:rerun-if-changed=windows-manifest.xml");
    let windows = tauri_build::WindowsAttributes::new()
        .app_manifest(include_str!("windows-manifest.xml"));
    tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows))
        .expect("failed to prepare Tauri application resources");
}
