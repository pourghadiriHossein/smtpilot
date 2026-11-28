use std::collections::{BTreeMap, HashMap};

use crate::pagination::TrashFilter;

#[derive(Debug, Clone, Default)]
pub struct JsonApiQueryOptions {
    pub filter: BTreeMap<String, String>,
    pub sort: Option<String>,
    pub include: Option<String>,
    pub select: Option<String>,
    pub trash: TrashFilter,
    pub page_number: usize,
    pub page_size: usize,
}

impl JsonApiQueryOptions {
    pub fn from_raw(params: &HashMap<String, String>) -> Self {
        let mut filter = BTreeMap::new();
        for (k, v) in params {
            if let Some(rest) = k.strip_prefix("filter[") {
                if let Some(field_key) = rest.strip_suffix(']') {
                    let trimmed_key = field_key.trim();
                    if !trimmed_key.is_empty() {
                        filter.insert(trimmed_key.to_string(), v.clone());
                    }
                }
            }
        }

        let sort = params
            .get("sort")
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let include = params
            .get("include")
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let select = params
            .get("select")
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let trash = TrashFilter::from_query(params.get("trash").map(|s| s.as_str()));

        let page_number = params
            .get("page[number]")
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(1)
            .max(1);
        let page_size = params
            .get("page[size]")
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(20)
            .clamp(1, 100);

        Self {
            filter,
            sort,
            include,
            select,
            trash,
            page_number,
            page_size,
        }
    }
}
