fn main() {
    println!("cargo:rerun-if-changed=assets/lancher.ico");
    winresource::WindowsResource::new()
        .set_icon_with_id("assets/lancher.ico", "1")
        .set("ProductName", "Lancher")
        .set("FileDescription", "Lancher")
        .compile()
        .expect("não foi possível compilar os recursos do executável");
}
