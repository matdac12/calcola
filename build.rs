// The icon is the only resource compiled by rc.exe. The manifest (per-monitor-v2
// DPI, Common Controls 6) goes on the linker line, so the exe keeps exactly one.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=calcola.manifest");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{dir}\\calcola.manifest");
        // Only on Windows, where the exe is linked: a check of this target from
        // another system has no C preprocessor for rc files.
        if cfg!(windows) {
            println!("cargo:rerun-if-changed=assets/calcola.rc");
            println!("cargo:rerun-if-changed=assets/calcola.ico");
            embed_resource::compile_for("assets/calcola.rc", ["calcola"], embed_resource::NONE)
                .manifest_optional()
                .expect("compile assets/calcola.rc");
        }
    }
}
