//! Uses the exact Rust implementation exercised by the temporary NAPI bridge.
#![forbid(unsafe_code)]

#[path = "../../auth-primitives/src/js.rs"]
pub mod js;
#[path = "../../auth-primitives/src/port.rs"]
pub mod port;
#[cfg(test)]
#[path = "../../auth-primitives/src/wire.rs"]
pub mod wire;

/// JSON's numbers and object property order as observed by the original JavaScript.
pub fn javascript_json(value: serde_json::Value) -> serde_json::Value {
    use serde_json::Value;
    match value {
        Value::Number(n) => js::number(n.as_f64().unwrap_or(f64::NAN)),
        Value::Array(items) => Value::Array(items.into_iter().map(javascript_json).collect()),
        Value::Object(map) => {
            let mut entries: Vec<_> = map.into_iter().collect();
            entries.sort_by_key(|(key, _)| {
                key.parse::<u32>()
                    .ok()
                    .filter(|n| *n != u32::MAX && n.to_string() == *key)
                    .map_or((1, 0), |n| (0, n))
            });
            Value::Object(
                entries
                    .into_iter()
                    .map(|(k, v)| (k, javascript_json(v)))
                    .collect(),
            )
        }
        other => other,
    }
}

pub fn dispatch(command: &str, argument: serde_json::Value) -> Result<serde_json::Value, String> {
    match command {
        "url-params" => port::construct_url_params(argument).map(serde_json::Value::String),
        "split-key" => port::process_str(argument),
        "error-code" => port::get_error_code(argument),
        _ => Err(format!("Unknown command: {command}")),
    }
}

#[cfg(test)]
mod tests {
    use super::{dispatch, javascript_json};
    use serde_json::json;

    #[test]
    fn dispatches_protocol_functions_without_node() -> Result<(), String> {
        assert_eq!(dispatch("error-code", json!({"error_code":-1}))?, json!(-1));
        assert_eq!(
            dispatch("split-key", json!("A😀B"))?,
            json!({"even":["A","B"],"odd":["😀"]})
        );
        assert!(dispatch("login", json!({})).is_err());
        Ok(())
    }

    #[test]
    fn json_boundary_matches_ieee754_and_property_order() -> Result<(), serde_json::Error> {
        let value = javascript_json(serde_json::from_str(
            "{\"code\":{\"10\":1,\"2\":9007199254740993}}",
        )?);
        assert_eq!(
            serde_json::to_string(&value)?,
            "{\"code\":{\"2\":9007199254740992.0,\"10\":1}}"
        );
        Ok(())
    }
}
