//! Defensas de red del cliente HTTP: nada llega a direcciones internas, solo se piden URL
//! http(s) sin credenciales y solo se descarga texto.
//!
//! La comprobación de la IP vive en el resolver del agente: la dirección que se verifica es
//! la misma a la que se conecta, así un DNS que cambie entre la verificación y la conexión
//! (DNS rebinding) no sirve para esquivarla. Se aplica a cada salto de redirect porque cada
//! uno resuelve su host de nuevo.
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use ureq::http::Uri;
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::NextTimeout;

use super::net::NetError;

/// Motivo con el que se bloquea una dirección interna.
pub(super) const INTERNAL: &str = "internal address";

/// Resolver del sistema que rechaza los destinos internos.
#[derive(Debug)]
pub(super) struct GuardedResolver {
    inner: DefaultResolver,
    /// Solo para las pruebas: deja pasar 127.0.0.1 y `::1` (ver `Client::with_loopback`).
    allow_loopback: bool,
}

impl GuardedResolver {
    pub(super) fn new(allow_loopback: bool) -> Self {
        Self {
            inner: DefaultResolver::default(),
            allow_loopback,
        }
    }
}

impl Resolver for GuardedResolver {
    fn resolve(
        &self,
        uri: &Uri,
        config: &ureq::config::Config,
        timeout: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let addrs = self.inner.resolve(uri, config, timeout)?;
        // Si alguna dirección es interna se descarta el host entero: no se elige entre ellas.
        if addrs
            .iter()
            .any(|addr| is_internal(addr.ip(), self.allow_loopback))
        {
            let blocked = NetError::Blocked {
                url: uri.to_string(),
                reason: INTERNAL,
            };
            return Err(ureq::Error::Io(io::Error::other(blocked)));
        }
        Ok(addrs)
    }
}

/// La dirección es de la propia máquina o de una red no pública.
fn is_internal(ip: IpAddr, allow_loopback: bool) -> bool {
    match ip {
        IpAddr::V4(v4) => is_internal_v4(v4, allow_loopback),
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            // `::ffff:10.0.0.1` es la misma dirección que `10.0.0.1`
            Some(v4) => is_internal_v4(v4, allow_loopback),
            None => is_internal_v6(v6, allow_loopback),
        },
    }
}

fn is_internal_v4(ip: Ipv4Addr, allow_loopback: bool) -> bool {
    let [a, b, ..] = ip.octets();
    let cgnat = a == 100 && (64..128).contains(&b);
    (ip.is_loopback() && !allow_loopback)
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_multicast()
        || ip.is_broadcast()
        || cgnat
}

fn is_internal_v6(ip: Ipv6Addr, allow_loopback: bool) -> bool {
    let first = ip.segments()[0];
    let unique_local = first & 0xfe00 == 0xfc00; // fc00::/7
    let link_local = first & 0xffc0 == 0xfe80; // fe80::/10
    (ip.is_loopback() && !allow_loopback)
        || ip.is_unspecified()
        || ip.is_multicast()
        || unique_local
        || link_local
}

/// Solo `http`/`https` y sin `usuario:clave@`; devuelve el esquema.
pub(super) fn check_url(uri: &Uri) -> Result<&str, NetError> {
    let authority = uri.authority().map(|a| a.as_str());
    match (uri.scheme_str(), authority) {
        (Some(scheme @ ("http" | "https")), Some(authority)) => {
            if authority.contains('@') {
                return Err(NetError::Other(format!(
                    "credentials in the URL are not allowed: {}",
                    uri.host().unwrap_or(authority)
                )));
            }
            Ok(scheme)
        }
        _ => Err(NetError::Other(format!(
            "solo se admiten URL http(s): {uri}"
        ))),
    }
}

/// El tipo MIME (sin parámetros) es texto que se puede leer: `text/*`, JSON o XML.
pub(super) fn is_textual(mime: &str) -> bool {
    mime.starts_with("text/")
        || matches!(mime, "application/json" | "application/xml")
        || mime
            .strip_prefix("application/")
            .is_some_and(|subtype| subtype.ends_with("+json") || subtype.ends_with("+xml"))
}

/// Destino absoluto de un `Location` respecto de la URL que lo devolvió.
pub(super) fn join(base: &Uri, location: &str) -> Result<Uri, NetError> {
    let target = if location.contains("://") {
        location.to_owned()
    } else {
        let scheme = base.scheme_str().unwrap_or("http");
        let authority = base.authority().map_or("", |a| a.as_str());
        let path = base.path();
        if let Some(rest) = location.strip_prefix("//") {
            format!("{scheme}://{rest}")
        } else if location.starts_with('/') {
            format!("{scheme}://{authority}{location}")
        } else {
            // relativo a la carpeta de la URL actual
            let dir = &path[..path.rfind('/').map_or(0, |i| i + 1)];
            format!("{scheme}://{authority}{dir}{location}")
        }
    };
    target
        .parse()
        .map_err(|e| NetError::Other(format!("invalid redirect `{location}`: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn internal(ip: &str) -> bool {
        is_internal(ip.parse().unwrap(), false)
    }

    #[test]
    fn classifies_internal_addresses() {
        for ip in [
            "127.0.0.1",
            "10.0.0.1",
            "172.16.5.4",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "100.127.255.255",
            "0.0.0.0",
            "224.0.0.1",
            "::1",
            "::",
            "fc00::1",
            "fd12:3456::1",
            "fe80::1",
            "ff02::1",
            "::ffff:10.0.0.1",
            "::ffff:127.0.0.1",
        ] {
            assert!(internal(ip), "{ip} debía ser interna");
        }
        for ip in [
            "8.8.8.8",
            "100.63.0.1",
            "100.128.0.1",
            "172.32.0.1",
            "2606:4700::1",
        ] {
            assert!(!internal(ip), "{ip} debía ser pública");
        }
    }

    #[test]
    fn loopback_exception_keeps_the_rest_blocked() {
        assert!(!is_internal("127.0.0.1".parse().unwrap(), true));
        assert!(!is_internal("::1".parse().unwrap(), true));
        assert!(is_internal("10.0.0.1".parse().unwrap(), true));
    }

    #[test]
    fn accepts_only_textual_types() {
        for mime in [
            "text/html",
            "text/plain",
            "application/json",
            "application/ld+json",
            "application/atom+xml",
        ] {
            assert!(is_textual(mime), "{mime}");
        }
        for mime in ["image/png", "application/pdf", "application/octet-stream"] {
            assert!(!is_textual(mime), "{mime}");
        }
    }

    #[test]
    fn rejects_foreign_schemes_and_credentials() {
        assert!(check_url(&"https://a.org/x".parse().unwrap()).is_ok());
        assert!(check_url(&"ftp://a.org/x".parse().unwrap()).is_err());
        let err = check_url(&"http://user:pw@a.org/".parse().unwrap()).unwrap_err();
        assert!(!err.to_string().contains("pw"));
    }

    #[test]
    fn joins_relative_redirects() {
        let base: Uri = "http://a.org/dir/page?q=1".parse().unwrap();
        for (location, expected) in [
            ("http://b.org/x", "http://b.org/x"),
            ("//b.org/x", "http://b.org/x"),
            ("/root", "http://a.org/root"),
            ("sibling", "http://a.org/dir/sibling"),
        ] {
            assert_eq!(join(&base, location).unwrap().to_string(), expected);
        }
    }
}
