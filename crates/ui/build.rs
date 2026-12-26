fn main() {
    let how = slint_build::CompilerConfiguration::new().with_style("fluent-dark".into());
    slint_build::compile_with_config("ui/all.slint", how).expect("the pages");
}
