#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

/// The player is a static page with the simulator compiled to WebAssembly, so
/// the shell exposes no commands to it.
fn main() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("the GrandPhysics player could not open its window");
}
