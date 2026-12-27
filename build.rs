fn main() {
    println!("cargo:rerun-if-changed=assets/catcursor.ico");
    if cfg!(target_os = "windows") {
        tauri_winres::WindowsResource::new()
            .set_icon("assets/catcursor.ico")
            .set("ProductName", "CatCursor")
            .set("FileDescription", "CatCursor · 猫猫光标")
            .compile()
            .expect("embed application icon");
    }
}
