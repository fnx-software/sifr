fn main() {
    let dist = std::path::Path::new("../dist");
    println!("cargo:rerun-if-changed=../dist");
    if !dist.join("editor.bundle.js").is_file() {
        panic!("Studio UI is not built. From the repository root run: npm --prefix studio ci --ignore-scripts && npm --prefix studio run build");
    }
    tauri_build::build()
}
