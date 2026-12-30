//! The owner's public key as text, to keep it in a file.

use core::fmt;

use p256::ecdsa::VerifyingKey;

/// The size of a public key as bytes (its "compressed" form).
const KEY_LEN: usize = 33;

/// Reads a public key written as 66 hexadecimal digits (spaces and line
/// ends around it are fine). `None` if it is anything else.
pub fn parse_public_key(text: &str) -> Option<VerifyingKey> {
    // `as_chunks::<2>()`: the digits two by two, and what is left over.
    let (pairs, []) = text.trim().as_bytes().as_chunks::<2>() else {
        return None;
    };
    let mut bytes = [0; KEY_LEN];
    if pairs.len() != KEY_LEN {
        return None;
    }
    for (byte, [high, low]) in bytes.iter_mut().zip(pairs) {
        *byte = digit(*high)? << 4 | digit(*low)?;
    }
    VerifyingKey::from_sec1_bytes(&bytes).ok()
}

fn digit(character: u8) -> Option<u8> {
    // `to_digit(16)` is at most 15: `as u8` cannot lose anything.
    char::from(character).to_digit(16).map(|digit| digit as u8)
}

/// Writes a public key the way [`parse_public_key`] reads it.
pub struct PublicKeyText<'a>(pub &'a VerifyingKey);

impl fmt::Display for PublicKeyText<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for byte in self.0.to_sec1_point(true).as_bytes() {
            write!(f, "{byte:02x}")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use std::format;
    use std::string::ToString;

    use p256::ecdsa::SigningKey;

    use super::*;

    #[test]
    fn a_key_survives_the_trip() {
        for seed in 1..20 {
            let key = *SigningKey::from_slice(&[seed; 32]).unwrap().verifying_key();
            let text = PublicKeyText(&key).to_string();
            assert_eq!(text.len(), 2 * KEY_LEN);
            assert_eq!(parse_public_key(&format!("{text}\n")), Some(key));
        }
    }

    #[test]
    fn anything_else_is_refused() {
        let key = *SigningKey::from_slice(&[7; 32]).unwrap().verifying_key();
        let text = PublicKeyText(&key).to_string();
        for wrong in [
            "",
            "\n",
            "hello",
            &text[1..],
            &text[2..],
            &format!("{text}00"),
        ] {
            assert_eq!(parse_public_key(wrong), None, "{wrong}");
        }
        assert_eq!(parse_public_key(&text.replace(&text[..2], "zz")), None);
        assert_eq!(parse_public_key(&"é".repeat(KEY_LEN)), None);
    }
}
