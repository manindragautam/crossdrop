use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=res/app.rc");
    println!("cargo:rerun-if-changed=res/app.manifest");
    println!("cargo:rerun-if-changed=res/nomanifest.spec");
    println!("cargo:rerun-if-changed=res/crossdrop.ico");

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "windows" {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
    let res_obj = out_dir.join("app.o");

    let status = Command::new("windres")
        .args(["res/app.rc", "-o"])
        .arg(&res_obj)
        .status()
        .expect("failed to run windres (ensure MinGW windres is in PATH)");

    assert!(status.success(), "windres failed with status {status}");

    println!("cargo:rustc-link-arg=-specs=res/nomanifest.spec");
    println!("cargo:rustc-link-arg={}", res_obj.display());
    for lib in [
        "ws2_32", "shell32", "gdi32", "user32", "dwmapi", "ole32", "uuid", "advapi32", "bcrypt",
    ] {
        println!("cargo:rustc-link-lib={lib}");
    }
}
