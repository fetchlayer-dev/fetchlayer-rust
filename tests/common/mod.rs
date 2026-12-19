//! Shared test helpers.
#![allow(dead_code)]

use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;

/// Drop nulls, empty arrays and empty objects, so "absent" and "empty" compare equal.
pub fn normalize(v: Value) -> Option<Value> {
    match v {
        Value::Null => None,
        Value::Array(a) => {
            let a: Vec<Value> = a
                .into_iter()
                .map(|x| normalize(x).unwrap_or(Value::Null))
                .collect();
            if a.is_empty() {
                None
            } else {
                Some(Value::Array(a))
            }
        }
        Value::Object(o) => {
            let o: serde_json::Map<String, Value> = o
                .into_iter()
                .filter_map(|(k, v)| normalize(v).map(|v| (k, v)))
                .collect();
            if o.is_empty() {
                None
            } else {
                Some(Value::Object(o))
            }
        }
        Value::Number(n) => Some(Value::from(n.as_f64().unwrap_or(0.0))),
        other => Some(other),
    }
}

/// Paths where `a` and `b` differ.
pub fn diff(a: &Option<Value>, b: &Option<Value>, path: &str, out: &mut Vec<String>) {
    match (a, b) {
        (Some(Value::Object(x)), Some(Value::Object(y))) => {
            for k in x.keys().chain(y.keys().filter(|k| !x.contains_key(*k))) {
                diff(
                    &x.get(k).cloned(),
                    &y.get(k).cloned(),
                    &format!("{path}.{k}"),
                    out,
                );
            }
        }
        (Some(Value::Array(x)), Some(Value::Array(y))) if x.len() == y.len() => {
            for (i, (p, q)) in x.iter().zip(y).enumerate() {
                diff(
                    &Some(p.clone()),
                    &Some(q.clone()),
                    &format!("{path}[{i}]"),
                    out,
                );
            }
        }
        _ if a == b => {}
        _ => out.push(format!("{path}: json={} typed={}", short(a), short(b))),
    }
}

fn short(v: &Option<Value>) -> String {
    let s = v
        .as_ref()
        .map(|v| v.to_string())
        .unwrap_or_else(|| "absent".into());
    if s.len() > 80 {
        format!(
            "{}…",
            &s[..s.char_indices().nth(80).map(|(i, _)| i).unwrap_or(s.len())]
        )
    } else {
        s
    }
}

/// Deserialize `json` into `T`, serialize it back and require nothing was lost.
pub fn assert_lossless<T: DeserializeOwned + Serialize>(json: &str, name: &str) {
    let original: Value = serde_json::from_str(json).unwrap();
    let typed: T = serde_json::from_value(original.clone())
        .unwrap_or_else(|e| panic!("{name}: does not deserialize: {e}"));
    let back = serde_json::to_value(&typed).unwrap();
    let mut out = Vec::new();
    diff(&normalize(original), &normalize(back), "$", &mut out);
    assert!(
        out.is_empty(),
        "{name}: data lost or changed:\n  {}",
        out.join("\n  ")
    );
}
