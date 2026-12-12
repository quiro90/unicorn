//! Descompresión de Zstandard con tope: el tamaño que declara el contenido no es de fiar.
use std::io::{Error, Read, Result};

use ruzstd::decoding::StreamingDecoder;

/// `data` descomprimido; un error si pasa de `limit` bytes.
pub fn decode(data: &[u8], limit: usize) -> Result<Vec<u8>> {
    let decoder = StreamingDecoder::new(data).map_err(|e| Error::other(e.to_string()))?;
    let mut out = Vec::new();
    decoder.take(limit as u64 + 1).read_to_end(&mut out)?;
    if out.len() > limit {
        return Err(Error::other("compressed content too large"));
    }
    Ok(out)
}

#[cfg(test)]
pub fn encode(data: &[u8]) -> Vec<u8> {
    ruzstd::encoding::compress_to_vec(data, ruzstd::encoding::CompressionLevel::Fastest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_over_the_limit_or_damaged_is_an_error() {
        let text = "usemos SQLite con WAL; ".repeat(1_000);
        let packed = encode(text.as_bytes());
        assert_eq!(decode(&packed, text.len()).unwrap(), text.as_bytes());
        assert!(decode(&packed, text.len() - 1).is_err());
        assert!(decode(&packed[..packed.len() / 2], text.len()).is_err());
        assert!(decode(b"no es zstd", text.len()).is_err());
    }
}
