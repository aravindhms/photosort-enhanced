use crate::error::Result;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

const HASH_BUF_SIZE: usize = 64 * 1024;

/// Computes the BLAKE3 digest of a file using streaming 64 KiB reads.
pub fn hash_file_blake3(path: &Path) -> Result<String> {
    let file = File::open(path)?;
    let mut reader = BufReader::with_capacity(HASH_BUF_SIZE, file);
    let mut hasher = blake3::Hasher::new();
    let mut buf = [0u8; HASH_BUF_SIZE];

    loop {
        let read_bytes = reader.read(&mut buf)?;
        if read_bytes == 0 {
            break;
        }
        hasher.update(&buf[..read_bytes]);
    }

    Ok(hasher.finalize().to_hex().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn blake3_streams_across_multiple_64k_chunks() {
        let mut f1 = NamedTempFile::new().unwrap();
        let mut f2 = NamedTempFile::new().unwrap();
        let payload_a = vec![0x41u8; 150 * 1024];
        let mut payload_b = payload_a.clone();
        payload_b[140 * 1024] = 0x42;

        f1.write_all(&payload_a).unwrap();
        f2.write_all(&payload_b).unwrap();

        let h1 = hash_file_blake3(f1.path()).unwrap();
        let h1_again = hash_file_blake3(f1.path()).unwrap();
        let h2 = hash_file_blake3(f2.path()).unwrap();

        assert_eq!(h1.len(), 64);
        assert_eq!(h1, h1_again);
        assert_ne!(h1, h2);
    }
}
