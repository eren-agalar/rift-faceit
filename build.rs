fn main() {
    println!("cargo:rerun-if-changed=assets/rift.ico");
    let mut r = tauri_winres::WindowsResource::new();
    r.set_icon("assets/rift.ico")
        .set("ProductName", "Rift")
        .set("FileDescription", "Rift for FACEIT")
        .set("OriginalFilename", "Rift.exe");
    r.compile().unwrap();
}
