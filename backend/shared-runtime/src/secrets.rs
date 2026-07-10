//! Secret helpers: constant-time comparison and SHA-256 hex fingerprint
//! for rotating settings without revealing the raw value.
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

pub fn constant_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.ct_eq(b).into()
}

pub fn sha256_hex(input: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input);
    let digest = hasher.finalize();
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn fingerprint(secret: &str, chars: usize) -> String {
    let hex = sha256_hex(secret.as_bytes());
    let take = chars.min(hex.len());
    hex[..take].to_string()
}
