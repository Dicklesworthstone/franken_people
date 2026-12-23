//! Decode user-supplied JSON before any object can discard repeated fields.
use crate::{Error, MAX_INPUT_BYTES, Result};
use serde::de::{self, DeserializeSeed, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Value};
use std::fmt;

/// Read one bounded JSON value, rejecting duplicate keys at every depth.
/// Use this on the original bytes. An already constructed map has lost that information.
pub fn json_input(bytes: &[u8]) -> Result<Value> {
    if bytes.len() > MAX_INPUT_BYTES {
        return Err(Error::new(
            "too_large",
            "Input exceeds one MiB",
            "Pass a compact request or clip.",
        ));
    }
    let mut reader = serde_json::Deserializer::from_slice(bytes);
    let value = Field(&mut String::new())
        .deserialize(&mut reader)
        .map_err(|e| {
            let duplicate = e.to_string().starts_with("duplicate field at ");
            let mut err = Error::json(e);
            if duplicate {
                err.hint =
                    "Supply each field once, including keys written with Unicode escapes.".into();
            }
            err
        })?;
    reader.end().map_err(Error::json)?;
    Ok(value)
}

/// Decode a typed value after enforcing the common input limits and key rules.
pub fn read_json<T: de::DeserializeOwned>(bytes: &[u8]) -> Result<T> {
    serde_json::from_value(json_input(bytes)?).map_err(Error::json)
}

// Reuse one JSON Pointer while descending. The serde_json reader retains
// its usual recursion limit, number parsing and UTF-8 checks.
struct Field<'a>(&'a mut String);

impl<'de> DeserializeSeed<'de> for Field<'_> {
    type Value = Value;

    fn deserialize<D: de::Deserializer<'de>>(self, de: D) -> std::result::Result<Value, D::Error> {
        de.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Field<'_> {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a JSON value")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> std::result::Result<Value, A::Error> {
        let mut fields = Map::new();
        let len = self.0.len();
        while let Some(key) = map.next_key::<String>()? {
            self.0.push('/');
            self.0.push_str(&key.replace('~', "~0").replace('/', "~1"));
            if fields.contains_key(&key) {
                let path: String = self.0.chars().take(256).collect();
                return Err(de::Error::custom(format!("duplicate field at {path:?}")));
            }
            fields.insert(key, map.next_value_seed(Field(self.0))?);
            self.0.truncate(len);
        }
        Ok(Value::Object(fields))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> std::result::Result<Value, A::Error> {
        let mut items = Vec::new();
        let len = self.0.len();
        loop {
            self.0.push('/');
            self.0.push_str(&items.len().to_string());
            let item = seq.next_element_seed(Field(self.0))?;
            self.0.truncate(len);
            match item {
                Some(value) => items.push(value),
                None => return Ok(Value::Array(items)),
            }
        }
    }

    fn visit_unit<E>(self) -> std::result::Result<Value, E> {
        Ok(Value::Null)
    }
    fn visit_bool<E>(self, v: bool) -> std::result::Result<Value, E> {
        Ok(Value::Bool(v))
    }
    fn visit_str<E>(self, v: &str) -> std::result::Result<Value, E> {
        Ok(Value::from(v))
    }
    fn visit_f64<E>(self, v: f64) -> std::result::Result<Value, E> {
        Ok(Value::from(v))
    }
    fn visit_u64<E>(self, v: u64) -> std::result::Result<Value, E> {
        Ok(Value::from(v))
    }
    fn visit_i64<E>(self, v: i64) -> std::result::Result<Value, E> {
        Ok(Value::from(v))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reject_duplicated_decoded_names_even_in_arrays() {
        let e = json_input(br#"{"a/b":[{},{"~q":123,"\u007eq":456}]}"#).unwrap_err();
        assert_eq!(e.code, "invalid_json");
        assert!(e.message.contains("/a~1b/1/~0q"));
        assert!(e.hint.contains("once"));
        for invalid in ["{}{}", r#"{"x":"\ud800"}"#, r#"{"x":1e900}"#, ""] {
            assert!(json_input(invalid.as_bytes()).is_err());
        }
        let mut bytes = vec![b' '; MAX_INPUT_BYTES];
        bytes[0] = b'0';
        assert_eq!(json_input(&bytes).unwrap(), 0);
        bytes.push(b' ');
        assert_eq!(json_input(&bytes).unwrap_err().code, "too_large");
    }

    #[test]
    fn preserve_the_normal_number_and_string_rules() {
        let text =
            br#"[true,null,-5,18446744073709551615,-0.0,1.0000000000000002,{"q":"\ud83d\ude00"}]"#;
        let ordinary: Value = serde_json::from_slice(text).unwrap();
        let decoded = json_input(text).unwrap();
        assert_eq!(decoded, ordinary);
        assert!(decoded[4].as_f64().unwrap().is_sign_negative());
    }
}
