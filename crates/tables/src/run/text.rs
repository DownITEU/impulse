//! A typed text as CE takes it for its record: CE writes past the record's size and skips what it cannot read, so a
//! text that does not fit is refused here.

use model::{Failure, FailureKind, Text};

use crate::{
    mapping::Form,
    texts::{BYTES_BAD, BYTES_LONG, Key, TEXT_LONG, text},
};

/// `typed` for a record of `form` that holds at most `size` of its units; refused, in the user's words, when it does
/// not fit.
pub fn encoded(typed: &str, form: Form, size: Option<u32>) -> Result<String, Failure> {
    let fits = |units: usize, long: Key| match size {
        Some(size) if units > size as usize => Err(refused(text(long).arg("count", f64::from(size)))),
        _ => Ok(()),
    };
    match form {
        Form::Utf8 => fits(typed.len(), TEXT_LONG).map(|()| typed.to_owned()),
        Form::Utf16 => fits(typed.encode_utf16().count(), TEXT_LONG).map(|()| typed.to_owned()),
        Form::Bytes { hex } => {
            let bytes = bytes(typed).ok_or_else(|| refused(text(BYTES_BAD)))?;
            fits(bytes.len(), BYTES_LONG)?;
            // CE reads a record's bytes in hex only when it shows hex.
            let byte =
                |byte: Option<u8>| byte.map_or_else(|| "??".to_owned(), |byte| if hex { format!("{byte:02X}") } else { byte.to_string() });
            Ok(bytes.into_iter().map(byte).collect::<Vec<_>>().join(" "))
        }
    }
}

/// Hex bytes, spaced or not; `None` for one kept as it is (`??`).
fn bytes(typed: &str) -> Option<Vec<Option<u8>>> {
    let mut bytes = Vec::new();
    for word in typed.split_whitespace() {
        // A word of one or two digits is a byte, a longer one its pairs.
        if !word.is_ascii() || word.len() > 2 && word.len() % 2 == 1 {
            return None;
        }
        for pair in word.as_bytes().chunks(2) {
            let pair = std::str::from_utf8(pair).ok()?;
            bytes.push(match pair {
                "?" | "??" => None,
                _ if pair.bytes().all(|b| b.is_ascii_hexdigit()) => Some(u8::from_str_radix(pair, 16).ok()?),
                _ => return None,
            });
        }
    }
    (!bytes.is_empty()).then_some(bytes)
}

fn refused(said: Text) -> Failure {
    Failure::new(FailureKind::Refused).saying(said)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_go_in_the_base_ce_reads_the_record_in() {
        assert_eq!(encoded("90 90 ??", Form::Bytes { hex: true }, Some(4)).unwrap(), "90 90 ??");
        assert_eq!(encoded("9090", Form::Bytes { hex: false }, Some(4)).unwrap(), "144 144");
        assert_eq!(encoded("a 0b", Form::Bytes { hex: true }, None).unwrap(), "0A 0B");
    }

    #[test]
    fn bytes_that_are_not_hex_or_do_not_fit_are_refused() {
        for typed in ["", "zz", "909", "+1", "9 0x"] {
            assert!(encoded(typed, Form::Bytes { hex: true }, None).is_err(), "{typed:?}");
        }
        assert!(encoded("90 90 90", Form::Bytes { hex: true }, Some(2)).is_err());
    }

    #[test]
    fn a_text_is_counted_in_its_records_units() {
        assert!(encoded("héllo", Form::Utf8, Some(5)).is_err(), "é is two UTF-8 bytes");
        assert_eq!(encoded("héllo", Form::Utf16, Some(5)).unwrap(), "héllo");
        assert_eq!(encoded("1+1", Form::Utf8, None).unwrap(), "1+1", "CE writes a text as it is");
    }
}
