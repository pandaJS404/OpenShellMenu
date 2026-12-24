//! Build script for OpenShellMenu.
//!
//! Emits rerun hints for bundled assets and on Windows embeds `assets/icon.ico`
//! and version metadata into the executable resource table via `winres`.

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.svg");
    println!("cargo:rerun-if-changed=assets/icon.png");
    println!("cargo:rerun-if-changed=assets/icon.ico");

    #[cfg(windows)]
    {
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "OpenShellMenu");
        res.set(
            "FileDescription",
            "OpenShellMenu - Native Windows 11 Context-Menu Manager",
        );
        res.set("CompanyName", "pandaJS404");
        if let Err(err) = res.compile() {
            println!("cargo:warning=failed to embed Windows icon resource: {err}");
        }
    }
}
