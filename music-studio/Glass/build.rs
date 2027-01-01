fn main() {
    if std::path::Path::new("target/native/libimm32.a").exists() {
        println!("cargo:rustc-link-search=native=target/native");
    }
}
