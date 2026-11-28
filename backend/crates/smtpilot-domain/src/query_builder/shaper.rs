use serde_json::{Map, Value};

pub fn shape_json(value: Value, select_query: &str) -> Value {
    let fields: Vec<String> = select_query
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();

    if fields.is_empty() {
        return value;
    }

    let mut included = Vec::new();
    let mut excluded = Vec::new();
    for field in fields {
        if let Some(stripped) = field.strip_prefix('-') {
            let clean = stripped.trim();
            if !clean.is_empty() {
                excluded.push(clean.to_string());
            }
        } else {
            included.push(field);
        }
    }

    shape_value(value, &included, &excluded)
}

fn shape_value(value: Value, included: &[String], excluded: &[String]) -> Value {
    match value {
        Value::Object(map) => {
            let is_direct_match = map
                .keys()
                .any(|k| matches_any(k, included) || matches_any(k, excluded));

            if !is_direct_match {
                let mut out = Map::new();
                for (k, v) in map {
                    let shaped = match v {
                        Value::Array(_) | Value::Object(_) => {
                            if k.eq_ignore_ascii_case("meta") {
                                v
                            } else {
                                shape_value(v, included, excluded)
                            }
                        }
                        other => other,
                    };
                    out.insert(k, shaped);
                }
                Value::Object(out)
            } else {
                Value::Object(shape_object(map, included, excluded))
            }
        }
        Value::Array(items) => Value::Array(
            items
                .into_iter()
                .map(|item| match item {
                    Value::Object(map) => Value::Object(shape_object(map, included, excluded)),
                    other => other,
                })
                .collect(),
        ),
        other => other,
    }
}

fn shape_object(
    map: Map<String, Value>,
    included: &[String],
    excluded: &[String],
) -> Map<String, Value> {
    let mut selected_keys: Vec<String> = if included.is_empty() {
        map.keys().cloned().collect()
    } else {
        map.keys()
            .filter(|k| matches_any(k, included))
            .cloned()
            .collect()
    };

    if !excluded.is_empty() {
        selected_keys.retain(|k| !excluded.iter().any(|f| matches_exact(k, f)));
    }

    let mut out = Map::new();
    for k in selected_keys {
        if let Some(val) = map.get(&k).cloned() {
            let nested_includes: Vec<String> = included
                .iter()
                .filter_map(|f| strip_prefix_field(&k, f))
                .collect();
            let nested_excludes: Vec<String> = excluded
                .iter()
                .filter_map(|f| strip_prefix_field(&k, f))
                .collect();

            if (!nested_includes.is_empty() || !nested_excludes.is_empty())
                && matches!(val, Value::Object(_) | Value::Array(_))
            {
                out.insert(k, shape_value(val, &nested_includes, &nested_excludes));
            } else {
                out.insert(k, val);
            }
        }
    }

    out
}

fn matches_exact(key: &str, field: &str) -> bool {
    let clean = field.trim();
    if clean.contains('.') {
        return false;
    }
    key.eq_ignore_ascii_case(clean)
}

fn matches_any(key: &str, fields: &[String]) -> bool {
    fields.iter().any(|f| {
        let root = f.split('.').next().unwrap_or(f).trim();
        key.eq_ignore_ascii_case(root)
    })
}

fn strip_prefix_field(key: &str, field: &str) -> Option<String> {
    let (root, rest) = field.trim().split_once('.')?;
    if key.eq_ignore_ascii_case(root.trim()) && !rest.trim().is_empty() {
        Some(rest.trim().to_string())
    } else {
        None
    }
}
