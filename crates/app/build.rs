//! Build script for the desktop app.
//!
//! On Windows it embeds the app icon (`assets/icons/app.ico`) and version info
//! into the executable. GPUI loads icon resource ID 1 for its window icon,
//! which is the ID `winresource` gives the main icon. On every other platform
//! this script does nothing; the macOS icon goes into the `.app` bundle
//! instead (see `scripts/bundle-macos.sh`).

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(windows)]
    windows::embed_resources();
}

#[cfg(windows)]
mod windows {
    pub fn embed_resources() {
        if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
            return;
        }
        let icon = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/icons/app.ico");
        println!("cargo:rerun-if-changed={icon}");

        let mut res = winresource::WindowsResource::new();
        // FileVersion and ProductVersion come from CARGO_PKG_VERSION.
        res.set_icon(icon)
            .set("ProductName", "Riot Asset Slicer")
            .set("FileDescription", "Riot Asset Slicer")
            .set("CompanyName", "Riot Games")
            .set("OriginalFilename", "riot-asset-slicer.exe")
            .set("InternalName", "riot-asset-slicer");
        if let Err(err) = res.compile() {
            panic!("failed to embed Windows resources: {err}");
        }
    }
}
