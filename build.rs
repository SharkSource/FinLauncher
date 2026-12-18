fn main() {
    println!("cargo:rerun-if-changed=assets/finlauncher.ico");
    winresource::WindowsResource::new()
        .set_icon_with_id("assets/finlauncher.ico", "1")
        .set("ProductName", "FinLauncher")
        .set("FileDescription", "FinLauncher")
        .compile()
        .expect("não foi possível compilar os recursos do executável");
}
