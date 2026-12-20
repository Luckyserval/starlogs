fn main() {
    let config = slint_build::CompilerConfiguration::new().with_style("fluent".into());
    slint_build::compile_with_config("ui/app.slint", config).expect("error en ui/app.slint");

    // Icono del .exe: recurso ya generado, así no hace falta windres para compilar.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") && std::path::Path::new("assets/icono.res").exists() {
        let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        println!("cargo:rustc-link-arg-bins={dir}/assets/icono.res");
    }
    println!("cargo:rerun-if-changed=assets/icono.res");
}
