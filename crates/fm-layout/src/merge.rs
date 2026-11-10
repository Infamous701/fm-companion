use serde_json::Value;

/// Merges `over` into `base`. Objects merge key by key, recursively; any other value in `over`
/// (scalar, array, or an object replacing a non-object) replaces the one in `base`.
pub(crate) fn deep_merge(base: &mut Value, over: Value) {
    match (base, over) {
        (Value::Object(base_map), Value::Object(over_map)) => {
            for (key, over_val) in over_map {
                match base_map.get_mut(&key) {
                    Some(base_val) if base_val.is_object() && over_val.is_object() => {
                        deep_merge(base_val, over_val)
                    }
                    _ => {
                        base_map.insert(key, over_val);
                    }
                }
            }
        }
        (base, over) => *base = over,
    }
}

#[cfg(test)]
mod tests {
    use super::deep_merge;
    use serde_json::json;

    #[test]
    fn nested_objects_merge() {
        let mut base = json!({
            "id": "a",
            "class_offsets": { "player": "0x288", "human_manager": "0x450" },
            "player": { "pace": { "offset": "0x26", "type": "u8" } }
        });
        deep_merge(
            &mut base,
            json!({ "id": "b", "class_offsets": { "human_manager": "0x440" } }),
        );
        assert_eq!(
            base,
            json!({
                "id": "b",
                "class_offsets": { "player": "0x288", "human_manager": "0x440" },
                "player": { "pace": { "offset": "0x26", "type": "u8" } }
            })
        );
    }

    #[test]
    fn arrays_and_scalars_replace() {
        let mut base = json!({ "keys": ["GK", "SW"], "offset": "0x1" });
        deep_merge(&mut base, json!({ "keys": ["ST"], "offset": "0x2" }));
        assert_eq!(base, json!({ "keys": ["ST"], "offset": "0x2" }));
    }

    #[test]
    fn object_replaces_scalar() {
        let mut base = json!({ "x": 1 });
        deep_merge(&mut base, json!({ "x": { "y": 2 } }));
        assert_eq!(base, json!({ "x": { "y": 2 } }));
    }
}
