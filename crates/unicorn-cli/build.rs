// Las gramáticas de tree-sitter (C) marcan su función de lenguaje con `__declspec(dllexport)`.
// Con MSVC, un exe que exporta símbolos hace que link.exe genere `unicorn.lib`/`unicorn.exp` y
// avise "Creando biblioteca…", que cargo muestra como warning (`linker_messages`). Nadie enlaza
// contra el exe, así que no se generan esos archivos.
fn main() {
    let target = std::env::var("TARGET").unwrap_or_default();
    if target.ends_with("-windows-msvc") {
        println!("cargo:rustc-link-arg-bins=/NOIMPLIB");
        println!("cargo:rustc-link-arg-bins=/NOEXP");
    }
}
