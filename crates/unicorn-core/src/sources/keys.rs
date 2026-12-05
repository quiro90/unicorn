//! Keys de API (Brave Search, tokens de servidores MCP) en el almacén seguro del sistema.
//!
//! Una key se referencia por su id (`UNICORN_KEY_BRAVE`) y nunca se escribe en un archivo:
//! ni en `unicorn.toml`, ni en `sources.db`, ni en la salida. El instalador (Go, con
//! `github.com/zalando/go-keyring`) las guarda con `Set("unicorn", <id>, <key>)` y
//! [`OsKeyStore`] las lee con exactamente el mismo nombre:
//!
//! | Sistema | Dónde queda la credencial |
//! |---|---|
//! | Windows | Credential Manager, credencial genérica con *target* `unicorn:<id>`, usuario `<id>` y la key en UTF-8 |
//! | macOS | Keychain, contraseña genérica con servicio `unicorn`, cuenta `<id>` y la key como `go-keyring-base64:<base64>` |
//! | Linux | Secret Service, atributos `service=unicorn` y `username=<id>` y la key en UTF-8 |
//!
//! Los pasos que no son obvios: en Windows el crate nombra por defecto `<id>.unicorn` y
//! guarda UTF-16, así que se fija el *target* a mano y se lee el blob crudo; en macOS
//! go-keyring codifica el valor con un prefijo que hay que deshacer.
use std::collections::{BTreeMap, HashMap};

use anyhow::{Context, Result};
use keyring_core::Error;

use super::SourceClient;
use crate::config::WebConfig;

/// Servicio con el que el instalador guarda las keys.
const SERVICE: &str = "unicorn";

/// Prefijos con los que go-keyring codifica el valor en macOS (`security` no admite todo
/// el texto): base64 y, en versiones viejas, hexadecimal.
const BASE64_PREFIX: &str = "go-keyring-base64:";
const HEX_PREFIX: &str = "go-keyring-encoded:";

/// Almacén de keys por id.
pub trait KeyStore: Send + Sync {
    /// La key de `id`; `None` si no existe o el almacén no está disponible.
    fn get(&self, id: &str) -> Result<Option<String>>;
}

/// Almacén seguro del sistema operativo.
pub struct OsKeyStore;

impl KeyStore for OsKeyStore {
    fn get(&self, id: &str) -> Result<Option<String>> {
        // El almacén por defecto se prepara una sola vez; si no se puede (Linux sin
        // Secret Service, por ejemplo), no hay keys.
        if keyring::Entry::store_status().is_err() {
            return Ok(None);
        }
        // Solo Windows necesita fijar el nombre: go-keyring la llama `servicio:cuenta` y el
        // crate, por defecto, `cuenta.servicio`.
        let target = format!("{SERVICE}:{id}");
        let mut modifiers = HashMap::new();
        if cfg!(windows) {
            modifiers.insert("target", target.as_str());
        }
        let entry = keyring_core::Entry::new_with_modifiers(SERVICE, id, &modifiers)
            .context("no se pudo preparar la credencial")?;
        // Se lee el blob crudo: el crate decodifica las contraseñas de Windows como UTF-16
        // y go-keyring las escribe en UTF-8.
        match entry.get_secret() {
            Ok(secret) => decode(&secret).map(Some),
            Err(Error::NoEntry | Error::NoDefaultStore | Error::NoStorageAccess(_)) => Ok(None),
            Err(e) => Err(e).context("no se pudo leer la key del almacén seguro"),
        }
    }
}

/// Texto de la key a partir de lo guardado (en macOS, deshaciendo el prefijo de go-keyring).
fn decode(secret: &[u8]) -> Result<String> {
    let text = std::str::from_utf8(secret).context("la key guardada no es texto UTF-8")?;
    if !cfg!(target_os = "macos") {
        return Ok(text.to_owned());
    }
    let bytes = if let Some(encoded) = text.strip_prefix(BASE64_PREFIX) {
        base64_decode(encoded)
    } else if let Some(encoded) = text.strip_prefix(HEX_PREFIX) {
        hex_decode(encoded)
    } else {
        return Ok(text.to_owned());
    };
    let bytes = bytes.context("la key guardada tiene un formato de go-keyring inválido")?;
    String::from_utf8(bytes).context("la key guardada no es texto UTF-8")
}

fn hex_decode(text: &str) -> Option<Vec<u8>> {
    let digits = text.as_bytes();
    if !digits.len().is_multiple_of(2) {
        return None;
    }
    digits
        .chunks(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok())
        .collect()
}

/// Base64 estándar (con o sin relleno `=`).
fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let (mut buffer, mut bits) = (0u32, 0);
    for byte in text.trim_end_matches('=').bytes() {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        buffer = buffer << 6 | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }
    Some(out)
}

/// Almacén en memoria para las pruebas: nunca toca el del sistema.
#[derive(Debug, Default, Clone)]
pub struct MemoryKeyStore(BTreeMap<String, String>);

impl MemoryKeyStore {
    /// Almacén sin keys.
    pub const fn empty() -> Self {
        Self(BTreeMap::new())
    }

    /// Agrega (o reemplaza) la key de `id`.
    pub fn with(mut self, id: &str, key: &str) -> Self {
        self.0.insert(id.to_owned(), key.to_owned());
        self
    }
}

impl KeyStore for MemoryKeyStore {
    fn get(&self, id: &str) -> Result<Option<String>> {
        Ok(self.0.get(id).cloned())
    }
}

/// El almacén que usa la CLI: el del sistema, salvo con el home de Unicorn redirigido
/// (`UNICORN_HOME`, que solo usan las pruebas), donde no se toca el real.
pub fn default_store() -> Box<dyn KeyStore> {
    match crate::index::home_override() {
        Some(_) => Box::new(MemoryKeyStore::default()),
        None => Box::new(OsKeyStore),
    }
}

/// Autenticación de una fuente o API que pide una key.
pub(crate) struct Auth {
    /// Cabecera con la que viaja la key.
    pub header: &'static str,
    /// Lo que va antes de la key en la cabecera (`Bearer `), o nada.
    pub prefix: &'static str,
    /// Id de la key por defecto (`[web.keys]` de `unicorn.toml` lo cambia).
    pub key_id: &'static str,
}

impl Auth {
    /// La key de `name`: el id de `[web.keys]` o el de por defecto, resuelto con [`resolve`].
    pub fn key(&self, name: &str, config: &WebConfig, store: &dyn KeyStore) -> Option<String> {
        let id = config.keys.get(name).map_or(self.key_id, String::as_str);
        resolve(store, id)
    }

    /// `client` con la key en su cabecera. La key vive solo en memoria.
    pub fn apply(&self, client: SourceClient, key: &str) -> SourceClient {
        client.with_auth(self.header, &format!("{}{key}", self.prefix))
    }
}

/// La key `id`: primero la variable de entorno con ese nombre y después el almacén. Un
/// almacén que no responde equivale a "sin key".
pub fn resolve(store: &dyn KeyStore, id: &str) -> Option<String> {
    std::env::var(id)
        .ok()
        .filter(|key| !key.is_empty())
        .or_else(|| store.get(id).ok().flatten())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn go_keyring_encodings_decode() {
        assert_eq!(base64_decode("dGVzdC1rZXk=").unwrap(), b"test-key");
        assert_eq!(base64_decode("dGVzdC1rZXk").unwrap(), b"test-key");
        assert_eq!(base64_decode("+/8=").unwrap(), [0xfb, 0xff]);
        assert!(base64_decode("no es base64!").is_none());
        assert_eq!(hex_decode("746573742d6b6579").unwrap(), b"test-key");
        assert!(hex_decode("7").is_none() && hex_decode("zz").is_none());
    }

    #[test]
    fn only_macos_undoes_the_go_keyring_prefix() {
        let stored = format!("{BASE64_PREFIX}dGVzdC1rZXk=");
        let expected = if cfg!(target_os = "macos") {
            "test-key"
        } else {
            stored.as_str()
        };
        assert_eq!(decode(stored.as_bytes()).unwrap(), expected);
        assert_eq!(decode(b"plain-key").unwrap(), "plain-key");
        assert!(decode(&[0xff, 0xfe]).is_err());
    }

    #[test]
    fn resolve_prefers_the_environment_over_the_store() {
        // `CARGO_PKG_NAME` la define cargo en toda ejecución de las pruebas
        let store = MemoryKeyStore::default().with("CARGO_PKG_NAME", "del almacén");
        assert_eq!(resolve(&store, "CARGO_PKG_NAME").unwrap(), "unicorn-core");
    }

    #[test]
    fn resolve_falls_back_to_the_store_and_tolerates_its_absence() {
        let store = MemoryKeyStore::default().with("UNICORN_KEY_TEST_ONLY", "k");
        assert_eq!(resolve(&store, "UNICORN_KEY_TEST_ONLY").unwrap(), "k");
        assert_eq!(resolve(&store, "UNICORN_KEY_MISSING"), None);

        struct Broken;
        impl KeyStore for Broken {
            fn get(&self, _: &str) -> Result<Option<String>> {
                anyhow::bail!("sin Secret Service")
            }
        }
        assert_eq!(resolve(&Broken, "UNICORN_KEY_MISSING"), None);
    }
}
