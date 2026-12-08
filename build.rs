fn main() {
    println!("cargo:rerun-if-changed=assets/windows/app.rc");
    println!("cargo:rerun-if-changed=assets/windows/app.manifest");
    println!("cargo:rerun-if-changed=assets/windows/app.ico");

    let env = |name| std::env::var(name).unwrap();
    let commas = format!(
        "VERSION_COMMAS={},{},{},0",
        env("CARGO_PKG_VERSION_MAJOR"),
        env("CARGO_PKG_VERSION_MINOR"),
        env("CARGO_PKG_VERSION_PATCH")
    );
    let text = format!("VERSION_TEXT=\"{}\"", env("CARGO_PKG_VERSION"));
    embed_resource::compile("assets/windows/app.rc", [commas, text])
        .manifest_required()
        .unwrap();
}
