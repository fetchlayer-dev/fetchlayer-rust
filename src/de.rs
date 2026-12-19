//! Forgiving deserializers for response fields.
//!
//! A response field whose JSON type differs from what this SDK expects (a
//! number sent as a string, an integer sent as `3.0`, an object where a string
//! was documented) must never fail the whole call. These helpers coerce the
//! obvious cases and otherwise leave the field empty.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};
use serde_json::Value;

/// Deserialize `T` from a JSON value, coercing common type drift.
pub(crate) fn coerce<T: DeserializeOwned>(v: Value) -> Option<T> {
    if v.is_null() {
        return None;
    }
    if let Ok(t) = T::deserialize(&v) {
        return Some(t);
    }
    match &v {
        // "123" -> 123, "1.5" -> 1.5, "true" -> true
        Value::String(s) => {
            let s = s.trim();
            if let Ok(n) = s.parse::<i64>() {
                if let Ok(t) = T::deserialize(&Value::from(n)) {
                    return Some(t);
                }
            }
            if let Ok(f) = s.parse::<f64>() {
                if let Some(n) = serde_json::Number::from_f64(f) {
                    if let Ok(t) = T::deserialize(&Value::Number(n)) {
                        return Some(t);
                    }
                }
            }
            match s {
                "true" | "false" => T::deserialize(&Value::Bool(s == "true")).ok(),
                _ => None,
            }
        }
        Value::Number(n) => {
            // 3.0 -> 3 for integer fields.
            if let Some(f) = n.as_f64() {
                if f.fract() == 0.0 && f.abs() < 9.0e15 {
                    if let Ok(t) = T::deserialize(&Value::from(f as i64)) {
                        return Some(t);
                    }
                }
            }
            // 123 -> "123" for string fields.
            T::deserialize(&Value::String(n.to_string())).ok()
        }
        Value::Bool(b) => T::deserialize(&Value::String(b.to_string())).ok(),
        _ => None,
    }
}

/// For `Option<T>` fields.
pub(crate) fn lenient<'de, D, T>(d: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned,
{
    let v = Value::deserialize(d)?;
    Ok(coerce(v))
}

#[allow(dead_code)] // unused only in a build with no list fields
/// For `Vec<T>` fields: `null` becomes empty, a single value becomes a
/// one-element list, and elements that cannot be read are skipped.
pub(crate) fn lenient_vec<'de, D, T>(d: D) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned,
{
    let v = Value::deserialize(d)?;
    Ok(match v {
        Value::Null => Vec::new(),
        Value::Array(items) => items
            .into_iter()
            .filter_map(|item| {
                // Keep nulls for Vec<Option<T>>.
                if item.is_null() {
                    T::deserialize(&Value::Null).ok()
                } else {
                    coerce(item)
                }
            })
            .collect(),
        other => coerce(other).into_iter().collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Deserialize, Debug, Default)]
    struct S {
        #[serde(default, deserialize_with = "lenient")]
        n: Option<i64>,
        #[serde(default, deserialize_with = "lenient")]
        f: Option<f64>,
        #[serde(default, deserialize_with = "lenient")]
        s: Option<String>,
        #[serde(default, deserialize_with = "lenient")]
        b: Option<bool>,
        #[serde(default, deserialize_with = "lenient_vec")]
        v: Vec<i64>,
        #[serde(default, deserialize_with = "lenient_vec")]
        o: Vec<Option<String>>,
    }

    fn p(j: &str) -> S {
        serde_json::from_str(j).unwrap()
    }

    #[test]
    fn coerces() {
        let s =
            p(r#"{"n":"42","f":"1.5","s":7,"b":"true","v":[1,"2",3.0,"x",null],"o":["a",null]}"#);
        assert_eq!(s.n, Some(42));
        assert_eq!(s.f, Some(1.5));
        assert_eq!(s.s.as_deref(), Some("7"));
        assert_eq!(s.b, Some(true));
        assert_eq!(s.v, vec![1, 2, 3]);
        assert_eq!(s.o, vec![Some("a".to_string()), None]);
    }

    #[test]
    fn never_fails() {
        let s = p(r#"{"n":{"a":1},"f":[1],"s":{"x":1},"b":5,"v":{"a":1},"o":null}"#);
        assert_eq!(s.n, None);
        assert_eq!(s.f, None);
        assert_eq!(s.s, None);
        assert_eq!(s.b, None);
        assert!(s.v.is_empty());
        assert!(s.o.is_empty());
        let s = p(r#"{"n":3.0,"v":7}"#);
        assert_eq!(s.n, Some(3));
        assert_eq!(s.v, vec![7]);
        let s = p(r#"{"n":null}"#);
        assert_eq!(s.n, None);
    }
}
