//! The display name lives in one place: `productName` in the desktop app's tauri.conf.json.
fn main() {
    let path = "../../apps/desktop/src-tauri/tauri.conf.json";
    println!("cargo:rerun-if-changed={path}");
    let conf: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    println!("cargo:rustc-env=APP_DISPLAY_NAME={}", conf["productName"].as_str().unwrap());
}
