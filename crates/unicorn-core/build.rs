// Los ejecutables de prueba y los ejemplos enlazan las gramáticas de tree-sitter, que exportan su
// función de lenguaje: con MSVC, link.exe genera `.lib`/`.exp` y avisa "Creando biblioteca…",
// que cargo muestra como warning (`linker_messages`). Es lo mismo que resuelve el `build.rs` de
// `unicorn-cli` para el binario; nadie enlaza contra estos ejecutables. `rustc-link-arg` solo
// llega a lo que se enlaza en este paquete (tests y ejemplos), no a quien lo usa.
fn main() {
    let target = std::env::var("TARGET").unwrap_or_default();
    if target.ends_with("-windows-msvc") {
        println!("cargo:rustc-link-arg=/NOIMPLIB");
        println!("cargo:rustc-link-arg=/NOEXP");
    }
}
