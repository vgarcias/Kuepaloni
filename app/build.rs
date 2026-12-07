//! Pone el icono y los datos de la aplicación dentro del .exe de Windows.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icon.ico");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/icon.ico")
        .set("ProductName", "Kuepaloni")
        .set("FileDescription", "Kuepaloni")
        .set("InternalName", "Kuepaloni")
        .set("OriginalFilename", "Kuepaloni.exe")
        .set("LegalCopyright", "Copyright (c) 2026 Victor Garcia Sanchez. Licencia MIT.");
    res.compile().expect("no se pudo incrustar el icono en el .exe");
}
