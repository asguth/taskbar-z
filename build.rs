//! Embute o icone (gerado por `TaskbarZ.exe --makeicon`) e as informacoes de versao no exe.

fn main() {
    println!("cargo:rerun-if-changed=assets/TaskbarZ.ico");
    println!("cargo:rerun-if-changed=assets/icones");
    gerar_indice_icones();
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut recurso = winresource::WindowsResource::new();
    if std::path::Path::new("assets/TaskbarZ.ico").exists() {
        recurso.set_icon("assets/TaskbarZ.ico");
    } else {
        println!("cargo:warning=assets/TaskbarZ.ico ainda nao existe: rode `TaskbarZ.exe --makeicon` e compile de novo");
    }
    recurso
        .set("ProductName", "Taskbar Z")
        .set("CompanyName", "Projeto Taskbar Z (código aberto)")
        .set("FileDescription", "Taskbar Z - barra de menus e dock para Windows")
        .set("InternalName", "TaskbarZ")
        .set("OriginalFilename", "TaskbarZ.exe")
        .set("LegalCopyright", "GPL-3.0-or-later")
        .set("Comments", "Codigo-fonte: https://github.com/asguth/taskbar-z");
    if let Err(e) = recurso.compile() {
        println!("cargo:warning=recursos nao embutidos no exe: {e}");
    }
}

/// Embute os SVGs da Phosphor (assets/icones/{regular,fill}) como uma tabela nome -> (regular, fill).
fn gerar_indice_icones() {
    let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets").join("icones");
    let mut nomes: Vec<String> = std::fs::read_dir(raiz.join("regular"))
        .map(|d| d.filter_map(|e| e.ok()).filter_map(|e| e.path().file_stem().map(|s| s.to_string_lossy().to_string())).collect())
        .unwrap_or_default();
    nomes.sort();
    let mut s = String::from("pub static ICONES: &[(&str, &str, &str)] = &[\n");
    for n in nomes {
        let reg = raiz.join("regular").join(format!("{n}.svg"));
        let fill = raiz.join("fill").join(format!("{n}.svg"));
        let fill = if fill.exists() { fill } else { reg.clone() };
        s += &format!("    ({n:?}, include_str!({:?}), include_str!({:?})),\n", reg.display().to_string(), fill.display().to_string());
    }
    s += "];\n";
    let saida = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("icones.rs");
    std::fs::write(saida, s).unwrap();
}
