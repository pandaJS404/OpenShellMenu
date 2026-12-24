//! Build script for OpenShellMenu.
//!
//! Emits rerun hints for bundled assets, copies the bundled `engine/` directory
//! next to the compiled executable in `target/<profile>/engine/`, and on Windows
//! embeds `assets/icon.ico` into the executable resource table via `winres`.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let src_path = entry.path();
        let file_name = entry.file_name();
        let dst_path = dst.join(&file_name);
        if file_type.is_dir() {
            copy_dir_recursive(&src_path, &dst_path)?;
        } else if file_type.is_file() {
            fs::copy(&src_path, &dst_path)?;
        }
    }
    Ok(())
}

fn find_target_profile_dir() -> Option<PathBuf> {
    let out_dir = PathBuf::from(env::var_os("OUT_DIR")?);
    out_dir
        .ancestors()
        .find(|p| p.file_name().is_some_and(|n| n == "build"))
        .and_then(Path::parent)
        .map(Path::to_path_buf)
}

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.svg");
    println!("cargo:rerun-if-changed=assets/icon.png");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=engine");

    if let (Some(manifest_dir), Some(profile_dir)) = (
        env::var_os("CARGO_MANIFEST_DIR").map(PathBuf::from),
        find_target_profile_dir(),
    ) {
        let engine_src = manifest_dir.join("engine");
        if engine_src.is_dir() {
            let engine_dst = profile_dir.join("engine");
            if let Err(err) = copy_dir_recursive(&engine_src, &engine_dst) {
                println!("cargo:warning=failed to copy bundled engine directory: {err}");
            }
        }
    }

    #[cfg(windows)]
    {
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        if let Err(err) = res.compile() {
            println!("cargo:warning=failed to embed Windows icon resource: {err}");
        }
    }
}
