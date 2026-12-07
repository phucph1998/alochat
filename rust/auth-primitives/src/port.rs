//! The Rust port of `primitives.ts`.
//!
//! Original function provenance: reference/auth-primitives/provenance.json.

#![forbid(unsafe_code)]
use crate::js;
use serde_json::{Value, json};

fn truthy(value: &Value) -> bool {
    !value.is_null()
        && !js::is_undefined(value)
        && js::as_number(value).map_or_else(
            || match value {
                Value::Bool(b) => *b,
                Value::String(s) => !s.is_empty(),
                _ => true,
            },
            |n| n != 0.0 && !n.is_nan(),
        )
}

fn js_string(value: &Value) -> Result<String, String> {
    if js::is_undefined(value) {
        return Ok("undefined".into());
    }
    if let Some(n) = js::as_number(value) {
        return Ok(js::number_to_string(n));
    }
    if let Some(units) = js::string_units(value) {
        return String::from_utf16(&units).map_err(|_| "URIError: URI malformed".into());
    }
    match value {
        Value::Null => Ok("null".into()),
        Value::Bool(b) => Ok(b.to_string()),
        Value::Array(items) => items
            .iter()
            .map(|v| {
                if v.is_null() || js::is_undefined(v) {
                    Ok(String::new())
                } else {
                    js_string(v)
                }
            })
            .collect::<Result<Vec<_>, _>>()
            .map(|parts| parts.join(",")),
        Value::Object(map) if map.contains_key("toString") => {
            Err("TypeError: Cannot convert object to primitive value".into())
        }
        _ => Ok("[object Object]".into()),
    }
}

fn uri_component(value: &Value) -> Result<String, String> {
    let mut encoded = String::new();
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for byte in js_string(value)?.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            encoded.push('%');
            encoded.push(char::from(HEX[usize::from(byte >> 4)]));
            encoded.push(char::from(HEX[usize::from(byte & 15)]));
        }
    }
    Ok(encoded)
}

fn array_index(key: &str) -> Option<u32> {
    key.parse::<u32>()
        .ok()
        .filter(|n| *n != u32::MAX && n.to_string() == key)
}

/// Port of `constructUrlParams` (`primitives.ts:1`).
pub fn construct_url_params(e: serde_json::Value) -> Result<String, String> {
    let entries: Vec<(String, Value)> = if let Some(units) = js::string_units(&e) {
        units
            .iter()
            .enumerate()
            .map(|(i, unit)| (i.to_string(), js::utf16_string(&[*unit])))
            .collect()
    } else if js::is_undefined(&e) || js::as_number(&e).is_some() {
        Vec::new()
    } else {
        match e {
            Value::Object(mut map) => {
                if map.len() == 1 && map.get("$object").is_some_and(Value::is_object) {
                    map = map
                        .remove("$object")
                        .and_then(|v| v.as_object().cloned())
                        .unwrap_or_default();
                }
                if map.contains_key("hasOwnProperty") {
                    return Err("TypeError: e.hasOwnProperty is not a function".into());
                }
                let mut pairs: Vec<_> = map.into_iter().collect();
                // Stable sorting keeps creation order for keys that are not array indices.
                pairs.sort_by_key(|(key, _)| array_index(key).map_or((1, 0), |i| (0, i)));
                pairs
            }
            Value::Array(items) => items
                .into_iter()
                .enumerate()
                .map(|(i, v)| (i.to_string(), v))
                .collect(),
            _ => Vec::new(),
        }
    };
    entries
        .iter()
        .map(|(key, value)| uri_component(value).map(|v| format!("{key}={v}")))
        .collect::<Result<Vec<_>, _>>()
        .map(|parts| parts.join("&"))
}

/// Port of `getErrorCode` (`primitives.ts:7`).
pub fn get_error_code(e: serde_json::Value) -> Result<serde_json::Value, String> {
    let object = e
        .as_object()
        .filter(|map| map.len() == 1)
        .and_then(|map| map.get("$object"))
        .filter(|v| v.is_object())
        .unwrap_or(&e);
    if let Some(code) = object.get("code").filter(|v| truthy(v)) {
        return Ok(code.clone());
    }
    if js::as_number(&e).is_some() {
        return Ok(e);
    }
    Ok(["error_code", "errorCode"]
        .iter()
        .find_map(|key| object.get(*key).filter(|v| truthy(v)))
        .cloned()
        .unwrap_or(Value::Null))
}

/// Port of `processStr` (`primitives.ts:12`).
pub fn process_str(e: serde_json::Value) -> Result<serde_json::Value, String> {
    let Some(units) = js::string_units(&e).filter(|u| !u.is_empty()) else {
        return Ok(json!({"even":null,"odd":null}));
    };
    let mut parts = [Vec::new(), Vec::new()];
    let (mut offset, mut index) = (0, 0);
    while offset < units.len() {
        let pair = (0xD800..=0xDBFF).contains(&units[offset])
            && units
                .get(offset + 1)
                .is_some_and(|u| (0xDC00..=0xDFFF).contains(u));
        let end = offset + if pair { 2 } else { 1 };
        parts[index % 2].push(js::utf16_string(&units[offset..end]));
        offset = end;
        index += 1;
    }
    Ok(json!({"even":parts[0],"odd":parts[1]}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn encodes_vietnamese_and_preserves_javascript_key_order() -> Result<(), String> {
        assert_eq!(
            construct_url_params(json!({"10":"ten","2":"two","name":"Máy 🦀"}))?,
            "2=two&10=ten&name=M%C3%A1y%20%F0%9F%A6%80"
        );
        Ok(())
    }

    #[test]
    fn splits_unicode_code_points_for_key_derivation() -> Result<(), String> {
        assert_eq!(
            process_str(json!("😀a🦀b"))?,
            json!({"even":["😀","🦀"],"odd":["a","b"]})
        );
        assert_eq!(process_str(json!(""))?, json!({"even":null,"odd":null}));
        Ok(())
    }

    #[test]
    fn preserves_error_priority_and_javascript_truthiness() -> Result<(), String> {
        assert_eq!(
            get_error_code(json!({"code":0,"error_code":-1,"errorCode":9}))?,
            json!(-1)
        );
        assert_eq!(
            get_error_code(json!({"code":[],"error_code":-1}))?,
            json!([])
        );
        assert_eq!(get_error_code(json!(0))?, json!(0));
        Ok(())
    }

    #[test]
    fn marker_shaped_plain_objects_remain_objects() -> Result<(), String> {
        assert_eq!(
            construct_url_params(json!({"$object":{"$num":"NaN"}}))?,
            "$num=NaN"
        );
        assert_eq!(
            process_str(json!({"$object":{"$utf16":[65]}}))?,
            json!({"even":null,"odd":null})
        );
        Ok(())
    }

    #[test]
    fn marker_object_return_roundtrips_through_binary_wire() -> Result<(), String> {
        let value = json!({"$object":{"$num":"NaN"}});
        let mut writer = crate::wire::Writer(Vec::new());
        crate::wire::write_dyn(&mut writer, &value);
        let mut reader = crate::wire::Reader::new(&writer.0);
        assert_eq!(crate::wire::read_dyn(&mut reader)?, value);
        Ok(())
    }

    #[test]
    fn invalid_unicode_property_names_are_rejected_without_data_loss() {
        let input = [7, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0xD8, 1];
        let mut reader = crate::wire::Reader::new(&input);
        assert!(crate::wire::read_dyn(&mut reader).is_err());
    }
}
