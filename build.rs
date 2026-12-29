// build.rs
fn main() {
    println!("cargo:rerun-if-changed=ui/");
    println!("cargo:rerun-if-env-changed=SLINT_STYLE");

    // SLINT_STYLE=material cargo build  → drugi stil, podrazumevano fluent
    let style = std::env::var("SLINT_STYLE").unwrap_or_else(|_| "fluent".to_string());
    let config = slint_build::CompilerConfiguration::new().with_style(style);

    slint_build::compile_with_config("ui/app.slint", config)
        .expect("Slint kompilacija nije uspela");
}
