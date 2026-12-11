fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=assets/icon_64.rgba");

    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico")
            .set("ProductName", "Battleship: Victory at Sea")
            .set("FileDescription", "Battleship: Victory at Sea");
        res.compile()
            .expect("failed to compile Windows icon resource for victory-at-sea-pc.exe");
    }
}
