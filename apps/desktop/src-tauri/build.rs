fn main() {
    // O frontend compilado é embutido no executável no build com a feature `custom-protocol`.
    // Sem isto, o Cargo não percebe mudanças em `dist/` e reaproveita um bundle antigo.
    println!("cargo:rerun-if-changed=../dist");
    tauri_build::build()
}
