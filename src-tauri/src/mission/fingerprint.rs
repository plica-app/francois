//! `fingerprint = hex(SHA-256(JCS(plan)))` (spec *The fingerprint*).
//!
//! The plan holds strings, booleans, integers, nulls, arrays and objects only — never a float —
//! so RFC 8785 reduces to: object keys sorted (by UTF-16 code unit; the plan's keys are ASCII, so
//! by byte), no whitespace, strings escaped as `serde_json` escapes them (`"`, `\`, control
//! characters; the rest verbatim). `serde_json` is built with `preserve_order` in this crate, so
//! the sort is done here and never left to the map.

use serde_json::Value;
use sha2::{Digest, Sha256};

/// The canonical text of `v`. A float (which the plan never holds) is written as `serde_json`
/// writes it.
pub(crate) fn canonical(v: &Value) -> String {
    let mut out = String::new();
    write(v, &mut out);
    out
}

fn write(v: &Value, out: &mut String) {
    match v {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
            out.push('{');
            for (i, k) in keys.into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&Value::String(k.clone()).to_string());
                out.push(':');
                write(&map[k], out);
            }
            out.push('}');
        }
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write(item, out);
            }
            out.push(']');
        }
        scalar => out.push_str(&scalar.to_string()),
    }
}

pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub(crate) fn fingerprint(plan: &Value) -> String {
    sha256_hex(canonical(plan).as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn keys_are_sorted_at_every_depth_and_spacing_is_dropped() {
        let v = json!({ "b": 1, "a": { "z": [true, null, "x"], "y": "é\n\"" } });
        assert_eq!(
            canonical(&v),
            r#"{"a":{"y":"é\n\"","z":[true,null,"x"]},"b":1}"#
        );
    }

    #[test]
    fn insertion_order_does_not_change_the_fingerprint() {
        let a = json!({ "v": 1, "head": "abc", "branch": "mission/DEMO-1" });
        let b = json!({ "branch": "mission/DEMO-1", "head": "abc", "v": 1 });
        assert_eq!(fingerprint(&a), fingerprint(&b));
        let c = json!({ "branch": "mission/DEMO-1", "head": "abd", "v": 1 });
        assert_ne!(fingerprint(&a), fingerprint(&c));
    }

    #[test]
    fn sha256_of_the_empty_string() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }
}
