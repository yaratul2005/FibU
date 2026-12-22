//! The Brain — FibU's built-in logical layer above the engines.
//!
//! Three organs:
//!  - Auto-collection: aggregates what the harness and the Endless Void
//!    have gathered (counts are reported, collection itself lives in
//!    harness.rs / void.rs).
//!  - Visual: the galaxy rendered for humans (galaxy.rs visual()).
//!  - Encryption (Vault): a keyed stream cipher for sealing knowledge
//!    chunks. Vault v1 is an educational FNV/xorshift cipher with an
//!    integrity tag — it demonstrates the datapath end to end and is
//!    labelled honestly; it is NOT AES and must not guard real secrets
//!    until a vetted cipher milestone replaces the primitive.

/// Derive a 64-bit key state from a passphrase (FNV-1a).
fn key_state(passphrase: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in passphrase.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    if h == 0 { 0x9e3779b97f4a7c15 } else { h }
}

fn next_byte(state: &mut u64) -> u8 {
    // xorshift64* key stream
    let mut x = *state;
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    *state = x;
    (x.wrapping_mul(0x2545F4914F6CDD1D) >> 56) as u8
}

fn integrity_tag(plain: &[u8], passphrase: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in passphrase.as_bytes().iter().chain(plain.iter()) {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{:08x}", (h >> 32) as u32)
}

/// Seal text: output is `<tag>:<hex ciphertext>`.
pub fn vault_lock(plain: &str, passphrase: &str) -> String {
    let mut state = key_state(passphrase);
    let cipher: Vec<u8> = plain.as_bytes().iter().map(|b| b ^ next_byte(&mut state)).collect();
    format!("{}:{}", integrity_tag(plain.as_bytes(), passphrase), crate::binary::bytes_to_hex(&cipher))
}

/// Open a sealed chunk. Wrong passphrases fail the integrity tag.
pub fn vault_unlock(sealed: &str, passphrase: &str) -> Result<String, String> {
    let mut parts = sealed.trim().splitn(2, ':');
    let (tag, hex) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    if tag.is_empty() || hex.is_empty() { return Err("sealed format is <tag>:<hex>".into()); }
    let cipher = crate::binary::hex_to_bytes(hex)?;
    let mut state = key_state(passphrase);
    let plain: Vec<u8> = cipher.iter().map(|b| b ^ next_byte(&mut state)).collect();
    if integrity_tag(&plain, passphrase) != tag {
        return Err("integrity tag mismatch — wrong passphrase or corrupted vault data".into());
    }
    String::from_utf8(plain).map_err(|e| e.to_string())
}

/// One-line brain status assembled from live subsystem counts.
pub fn status_line(harness_sources: usize, void_cycles: u64, last_blacksid: &str, data_chunks: usize, galaxy_state: &str) -> String {
    format!("brain: auto-collect[harness {harness_sources} sources · void {void_cycles} cycles · last {last_blacksid}] · knowledge {data_chunks} chunks · visual galaxy [{galaxy_state}] · vault ready (FIBU_VAULT_KEY)")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vault_roundtrips() {
        let sealed = vault_lock("knowledge is power", "test-key");
        assert_eq!(vault_unlock(&sealed, "test-key").unwrap(), "knowledge is power");
    }

    #[test]
    fn vault_rejects_wrong_key() {
        let sealed = vault_lock("knowledge is power", "test-key");
        assert!(vault_unlock(&sealed, "wrong-key").is_err());
    }
}
