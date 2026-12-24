fn main() {
    #[cfg(windows)]
    {
        // Reserve an 8 MiB main-thread stack on Windows (matching Zed/GPUI requirements)
        let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
        if target_env == "msvc" {
            println!("cargo:rustc-link-arg=/STACK:8388608");
        } else {
            println!("cargo:rustc-link-arg=-Wl,--stack,8388608");
        }

        println!("cargo:rerun-if-changed=assets/icon.ico");
        println!("cargo:rerun-if-env-changed=PATH");

        let mut res = winresource::WindowsResource::new();
        if std::path::Path::new("assets/icon.ico").exists() {
            res.set_icon("assets/icon.ico");
        }
        res.set("ProductName", "99x launcher");
        res.set("FileDescription", "99x launcher - CS2 Community Server Launcher");
        res.set("LegalCopyright", "Copyright (c) 2026 Keita, MITNC-1.0");
        if let Err(err) = res.compile() {
            println!("cargo:warning=winresource compile skipped: {err}");
        }
    }
}
