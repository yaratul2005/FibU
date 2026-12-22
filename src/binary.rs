//! Pure binary toolkit — everything in FibU reduces to bits.
//! Text <-> bits, bytes <-> hex, bit packing. No dependencies, fully
//! reversible, and mirrored in native/ (binary.h/binary.c, BinaryKit).

/// Pack bits (0/1) into bytes, MSB first (same as galaxy::pack_bits).
pub fn bits_to_bytes(bits: &[u8]) -> Vec<u8> {
    crate::galaxy::pack_bits(bits)
}

/// Unpack the first `count` bits of bytes into 0/1 values.
pub fn bytes_to_bits(bytes: &[u8], count: usize) -> Vec<u8> {
    crate::galaxy::unpack_bits(bytes, count)
}

/// Render bytes as a bit string, e.g. [0x46] -> "01000110".
pub fn bytes_to_bitstring(bytes: &[u8]) -> String {
    bytes_to_bits(bytes, bytes.len() * 8).chunks(8).map(|c| c.iter().map(|b| b.to_string()).collect::<String>()).collect::<Vec<_>>().join(" ")
}

/// Parse a bit string ("0100 0110" or "01000110") back into bytes.
pub fn bitstring_to_bytes(s: &str) -> Result<Vec<u8>, String> {
    let clean: String = s.chars().filter(|c| *c == '0' || *c == '1').collect();
    if clean.is_empty() || clean.len() % 8 != 0 {
        return Err("bit string length must be a positive multiple of 8".into());
    }
    let bits: Vec<u8> = clean.chars().map(|c| if c == '1' { 1 } else { 0 }).collect();
    Ok(bits_to_bytes(&bits))
}

pub fn bytes_to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn hex_to_bytes(s: &str) -> Result<Vec<u8>, String> {
    let s = s.trim();
    if s.len() % 2 != 0 { return Err("hex length must be even".into()); }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).map_err(|e| e.to_string())).collect()
}

/// Text -> binary view: UTF-8 bytes rendered as a bit string.
pub fn text_to_binary(text: &str) -> String { bytes_to_bitstring(text.as_bytes()) }

/// Binary view -> text (input must decode as UTF-8).
pub fn binary_to_text(bitstring: &str) -> Result<String, String> {
    let bytes = bitstring_to_bytes(bitstring)?;
    String::from_utf8(bytes).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_binary_roundtrip() {
        let bin = text_to_binary("FibU");
        assert!(bin.starts_with("01000110"));
        assert_eq!(binary_to_text(&bin).unwrap(), "FibU");
    }

    #[test]
    fn hex_roundtrip() {
        assert_eq!(hex_to_bytes(&bytes_to_hex(&[0xDE, 0xAD])).unwrap(), vec![0xDE, 0xAD]);
    }

    #[test]
    fn rejects_bad_bitstring() {
        assert!(bitstring_to_bytes("010").is_err());
    }
}
