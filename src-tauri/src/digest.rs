use sha2::{Digest, Sha256};

/// Lower-case hexadecimal SHA-256, available on every platform.
pub fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
