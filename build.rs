fn main() {
    println!("cargo:rerun-if-changed=assets/catcursor.ico");
    if cfg!(target_os = "windows") {
        tauri_winres::WindowsResource::new()
            .set_icon("assets/catcursor.ico")
            .set("ProductName", "宠物光标")
            .set("FileDescription", "宠物光标 · CatCursor")
            .compile()
            .expect("embed application icon");
    }
}
