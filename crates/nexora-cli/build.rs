use std::path::PathBuf;

fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
        // Si el crate está en <raíz>/crates/<crate>, sube dos niveles hasta <raíz>/icon.ico
        let icon_path = manifest_dir.join("../../icon.ico");

        println!("cargo:rerun-if-changed={}", icon_path.display());

        if icon_path.exists() {
            let mut res = winresource::WindowsResource::new();
            res.set_icon(icon_path.to_str().unwrap());
            if let Err(e) = res.compile() {
                panic!("No se pudo compilar el recurso de ícono: {}", e);
            }
        }
    }
}
