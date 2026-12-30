fn main() {
    let config = slint_build::CompilerConfiguration::new().with_style("fluent-dark".into());
    slint_build::compile_with_config("ui/app.slint", config).expect("la interfaz no compila");

    // El ícono y la versión que muestra Windows del ejecutable.
    println!("cargo:rerun-if-changed=iconos/moon.ico");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        winresource::WindowsResource::new()
            .set_icon("iconos/moon.ico")
            .set("ProductName", "Moon")
            .set("FileDescription", "Moon")
            .compile()
            .expect("no se pudo incluir el ícono");
    }
}
