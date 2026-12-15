//! Embute o TaskbarZ.exe ja compilado (target\release) e o icone.
//! Ordem: `cargo build --release -p taskbar-z` e depois `-p instalador`
//! (o script empacotar.ps1 faz tudo).

fn main() {
    let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf();
    let rel = raiz.join("target").join("release");
    // PACOTE_EXE aponta outro exe (ex.: compilado em outra pasta enquanto o de target\release roda).
    println!("cargo:rerun-if-env-changed=PACOTE_EXE");
    let p = std::env::var_os("PACOTE_EXE").map(std::path::PathBuf::from).unwrap_or_else(|| rel.join("TaskbarZ.exe"));
    if !p.exists() {
        panic!("{} nao existe: compile o taskbar-z em release antes", p.display());
    }
    println!("cargo:rerun-if-changed={}", p.display());
    println!("cargo:rustc-env=PACOTE_EXE={}", p.display());
    let ico = raiz.join("assets").join("TaskbarZ.ico");
    println!("cargo:rerun-if-changed={}", ico.display());
    let mut r = winresource::WindowsResource::new();
    r.set_icon(&ico.to_string_lossy())
        .set("ProductName", "Taskbar Z")
        .set("CompanyName", "Projeto Taskbar Z (código aberto)")
        .set("FileDescription", "Taskbar Z - instalador")
        .set("OriginalFilename", "TaskbarZ-Setup.exe")
        .set("LegalCopyright", "GPL-3.0-or-later")
        .set("Comments", "Codigo-fonte: https://github.com/asguth/taskbar-z");
    if let Err(e) = r.compile() {
        println!("cargo:warning=recursos nao embutidos: {e}");
    }
}
