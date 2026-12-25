fn main() {
    // the Steam version on Linux finds Valve's library (libsteam_api.so) next to the program
    if std::env::var_os("CARGO_FEATURE_STEAM").is_some() && std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        println!("cargo:rustc-link-arg=-Wl,-rpath,$ORIGIN");
    }
    // the icon, the version and the manifest go into the Windows exe
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set_manifest_file("assets/app.manifest");
        res.set("ProductName", "Flying Simulator");
        res.set("FileDescription", "Flying Simulator");
        res.set("CompanyName", "Flying Simulator");
        res.set("LegalCopyright", "Flying Simulator");
        res.set("OriginalFilename", "FlyingSimulator.exe");
        if let Err(e) = res.compile() { println!("cargo:warning=could not add the icon: {e}"); }
    }
}
