fn main() {
    println!("cargo:rerun-if-changed=assets/app.manifest");
    println!("cargo:rerun-if-changed=assets/app.debug.manifest");
    println!("cargo:rerun-if-changed=assets/icon.ico");

    #[cfg(windows)]
    {
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        // Embed highestAvailable UAC elevation in release builds;
        // keep debug/test builds asInvoker so `cargo test` runs without elevation prompts.
        let is_release = std::env::var("PROFILE").as_deref() == Ok("release");
        if is_release {
            res.set_manifest_file("assets/app.manifest");
        } else {
            res.set_manifest_file("assets/app.debug.manifest");
        }
        res.set("ProductName", "BorderlessRS");
        res.set("FileDescription", "BorderlessRS");
        res.set("OriginalFilename", "borderless-rs.exe");
        res.set("LegalCopyright", "GPL-2.0-or-later");
        if let Err(e) = res.compile() {
            println!("cargo:warning=Failed to embed Windows resources: {e}");
        }
    }
}
