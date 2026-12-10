//! Embute o TaskbarZ.exe e a DLL do Explorer ja compilados (target\release) e o icone.
//! Ordem: `cargo build --release -p taskbar-z -p taskbarz-explorer` e depois `-p instalador`
//! (o script empacotar.ps1 faz tudo).

fn main() {
    let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf();
    let rel = raiz.join("target").join("release");
    for (env, arq) in [("PACOTE_EXE", "TaskbarZ.exe"), ("PACOTE_DLL", "taskbarz_explorer.dll")] {
        let p = rel.join(arq);
        if !p.exists() {
            panic!("{} nao existe: compile o taskbar-z e o taskbarz-explorer em release antes", p.display());
        }
        println!("cargo:rerun-if-changed={}", p.display());
        println!("cargo:rustc-env={env}={}", p.display());
    }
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
