//! ID conversion used by the original mobile history transfer.
use crate::{ZaloClient, error::Result};
use std::collections::BTreeMap;

pub(crate) fn global_id_params(ids: &[String]) -> serde_json::Value {
    serde_json::json!({"globalUids":serde_json::json!(ids).to_string()})
}

impl ZaloClient {
    pub async fn resolve_sync_user_ids(&self, ids: &[String]) -> Result<BTreeMap<String, String>> {
        if ids.is_empty() {
            return Ok(BTreeMap::new());
        }
        let base = self
            .service_map()
            .pick_with_extra(&self.service_map().profile, "profile")?;
        let data = self
            .get_encrypted_value(
                &format!("{}/api/gid/decrypt", base.trim_end_matches('/')),
                &global_id_params(ids),
                &[],
            )
            .await?;
        Ok(parse_global_id_map(&data))
    }
}

fn parse_global_id_map(data: &serde_json::Value) -> BTreeMap<String, String> {
    data.get("data")
        .and_then(serde_json::Value::as_object)
        .map(|obj| {
            obj.iter()
                .filter_map(|(k, v)| {
                    v.as_str()
                        .map(str::to_owned)
                        .or_else(|| v.as_u64().map(|n| n.to_string()))
                        .filter(|s| !s.is_empty())
                        .map(|v| (k.clone(), v))
                })
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    #[test]
    fn global_id_response_uses_nested_data_like_original() {
        let map = super::parse_global_id_map(
            &serde_json::json!({"data":{"global-a":"desktop-a","global-b":123},"version":1}),
        );
        assert_eq!(
            map,
            std::collections::BTreeMap::from([
                ("global-a".into(), "desktop-a".into()),
                ("global-b".into(), "123".into())
            ])
        );
    }

    #[test]
    fn global_ids_are_json_encoded_inside_encrypted_params_like_original() {
        assert_eq!(
            super::global_id_params(&["global-a".into(), "global-b".into()]),
            serde_json::json!({"globalUids":"[\"global-a\",\"global-b\"]"})
        );
    }
}
