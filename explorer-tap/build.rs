//! Informacoes de versao na DLL (produto, descricao, licenca, origem). DLL sem nenhuma
//! identificacao e um dos sinais que os antivirus usam para desconfiar de um arquivo.

fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut r = winresource::WindowsResource::new();
    r.set("ProductName", "Taskbar Z")
        .set("CompanyName", "Projeto Taskbar Z (código aberto)")
        .set("FileDescription", "Taskbar Z - tema Liquid Glass do Explorador de Arquivos")
        .set("InternalName", "taskbarz_explorer")
        .set("OriginalFilename", "taskbarz_explorer.dll")
        .set("LegalCopyright", "GPL-3.0-or-later")
        .set("Comments", "Codigo-fonte: https://github.com/asguth/taskbar-z");
    if let Err(e) = r.compile() {
        println!("cargo:warning=recursos de versao nao embutidos na DLL: {e}");
    }
}
