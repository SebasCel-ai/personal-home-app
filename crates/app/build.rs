fn main() {
    let config = slint_build::CompilerConfiguration::new().with_style("fluent-dark".into());
    slint_build::compile_with_config("ui/app.slint", config).expect("la interfaz no compila");

    // El ícono y la versión que muestra Windows del ejecutable.
    println!("cargo:rerun-if-changed=iconos/quiet-home.ico");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        winresource::WindowsResource::new()
            .set_icon("iconos/quiet-home.ico")
            .set("ProductName", "Quiet Home")
            .set("FileDescription", "Quiet Home")
            .compile()
            .expect("no se pudo incluir el ícono");
    }
}
