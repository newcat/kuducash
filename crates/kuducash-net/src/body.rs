//! The response body cap (DOM-PRICE-PROVIDER 4.3): 1 MiB after decompression.

use std::io::{ErrorKind, Read};

use kuducash_app::price_run::ports::HttpFailure;

/// Reads all of `r`, failing with `TooLarge` once more than `cap` bytes arrive. It never
/// holds more than `cap + 1` bytes, however much a compressed stream expands.
///
/// # Errors
///
/// `TooLarge` past the cap, `TimedOut` when the reader times out, and `Connect` for
/// any other read failure (a reset connection, a corrupt compressed stream).
pub fn read_capped(r: impl Read, cap: usize) -> Result<Vec<u8>, HttpFailure> {
    let mut body = Vec::new();
    let limit = u64::try_from(cap).unwrap_or(u64::MAX).saturating_add(1);
    match r.take(limit).read_to_end(&mut body) {
        Ok(_) if body.len() > cap => Err(HttpFailure::TooLarge),
        Ok(_) => Ok(body),
        Err(err) if err.kind() == ErrorKind::TimedOut => Err(HttpFailure::TimedOut),
        Err(_) => Err(HttpFailure::Connect(
            "the response couldn't be read".to_owned(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Write};

    use flate2::Compression;
    use flate2::read::GzDecoder;
    use flate2::write::GzEncoder;

    use super::*;

    const MIB: usize = 1024 * 1024;

    #[test]
    fn dom_price_provider_ac8_response_size() {
        let zeros = vec![0u8; 2 * MIB];
        assert_eq!(
            read_capped(Cursor::new(&zeros), MIB),
            Err(HttpFailure::TooLarge)
        );

        let mut gzip = GzEncoder::new(Vec::new(), Compression::best());
        // Pseudo-random bytes compress less than zeros, so the stream is about 100 KiB.
        let mut state = 0x2545_f491_u32;
        let mut payload = Vec::with_capacity(2 * MIB);
        for i in 0..2 * MIB {
            if i % 40 == 0 {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                payload.push(state.to_le_bytes()[0]);
            } else {
                payload.push(b'0');
            }
        }
        gzip.write_all(&payload).unwrap();
        let compressed = gzip.finish().unwrap();
        let kib = compressed.len() / 1024;
        assert!((50..150).contains(&kib), "{kib} KiB");
        assert_eq!(
            read_capped(GzDecoder::new(Cursor::new(compressed)), MIB),
            Err(HttpFailure::TooLarge)
        );

        let exact = vec![7u8; MIB];
        assert_eq!(read_capped(Cursor::new(&exact), MIB), Ok(exact.clone()));
    }
}
