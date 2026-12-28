fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=icon.ico");
    tauri_winres::WindowsResource::new()
        .set_icon("icon.ico")
        .set("ProductName", "ACOUSTIC KITTY")
        .set("FileDescription", "ACOUSTIC KITTY Audio Recorder")
        .set("InternalName", "AcousticKitty")
        .set("OriginalFilename", "AcousticKitty.exe")
        .compile()
        .expect("Windows resource compilation");
}
