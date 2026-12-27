//! Names this version of the camera, or of its driver, by its source, so an app update asks for a webcam update only when the camera changed.
//! Two builds of the same source are not the same bytes, so the finished DLL can't be compared.
fn main() {
    let mut files: Vec<_> = std::fs::read_dir("src").unwrap().map(|f| f.unwrap().path()).collect();
    files.sort();
    files.push("Cargo.toml".into());
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for f in files {
        println!("cargo:rerun-if-changed={}", f.display());
        // Git may change line endings.
        for b in std::fs::read(f).unwrap().into_iter().filter(|b| *b != b'\r') {
            h = (h ^ b as u64).wrapping_mul(0x0100_0000_01b3);
        }
    }
    // The camera must also load on a PC without the Visual C++ runtime. The rest of the C library is part of Windows.
    if std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|e| e == "msvc") {
        for a in [
            "/NODEFAULTLIB:msvcrt.lib",
            "/NODEFAULTLIB:vcruntime.lib",
            "/NODEFAULTLIB:libucrt.lib",
            "/DEFAULTLIB:libcmt.lib",
            "/DEFAULTLIB:libvcruntime.lib",
            "/DEFAULTLIB:ucrt.lib",
        ] {
            println!("cargo:rustc-cdylib-link-arg={a}");
        }
    }
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rustc-env=SOURCE_BUILD={h:016x}");
}
