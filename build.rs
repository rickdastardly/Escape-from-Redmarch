//! Gives the Windows program its icon and the details Explorer shows for it.

fn main() {
    println!("cargo:rerun-if-changed=art/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("art/icon.ico");
        r.set("ProductName", "Escape from Redmarch");
        r.set("FileDescription", "Escape from Redmarch");
        r.compile().expect("the icon and version details");
    }
}
