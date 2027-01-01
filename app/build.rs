fn main() {
    println!("cargo:rustc-env=STENO_TESTS={}/../tests", std::env::var("CARGO_MANIFEST_DIR").unwrap());
    tauri_build::build()
}
