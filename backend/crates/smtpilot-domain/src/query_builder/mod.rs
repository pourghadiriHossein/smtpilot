pub mod filter;
pub mod options;
pub mod paged;
pub mod shaper;
pub mod sort;

pub use filter::{
    find_allowed, parse_filters, AllowedField, FieldCondition, FieldType, FilterExpr, FilterOp,
};
pub use options::JsonApiQueryOptions;
pub use paged::PagedResult;
pub use shaper::shape_json;
pub use sort::{parse_sort, SortDirection, SortSpec};

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::collections::{BTreeMap, HashMap};

    const SAMPLE_ALLOWED: &[AllowedField] = &[
        AllowedField {
            api_name: "id",
            db_column: "id",
            field_type: FieldType::Uuid,
        },
        AllowedField {
            api_name: "name",
            db_column: "name",
            field_type: FieldType::String,
        },
        AllowedField {
            api_name: "dailyQuota",
            db_column: "daily_quota",
            field_type: FieldType::Int,
        },
        AllowedField {
            api_name: "status",
            db_column: "status",
            field_type: FieldType::String,
        },
        AllowedField {
            api_name: "createdAt",
            db_column: "created_at",
            field_type: FieldType::DateTime,
        },
    ];

    #[test]
    fn parses_json_api_query_options_and_filters() {
        let mut raw = HashMap::new();
        raw.insert("filter[name]".to_string(), "Acme".to_string());
        raw.insert("filter[dailyQuota]".to_string(), ">=1000".to_string());
        raw.insert("filter[status]".to_string(), "active|suspended".to_string());
        raw.insert(
            "filter[$or]".to_string(),
            "name:==Core|dailyQuota:>5000".to_string(),
        );
        raw.insert("sort".to_string(), "-dailyQuota,name".to_string());
        raw.insert("select".to_string(), "id,name".to_string());
        raw.insert("trash".to_string(), "1".to_string());
        raw.insert("page[number]".to_string(), "2".to_string());
        raw.insert("page[size]".to_string(), "25".to_string());

        let opts = JsonApiQueryOptions::from_raw(&raw);
        assert_eq!(opts.page_number, 2);
        assert_eq!(opts.page_size, 25);
        assert_eq!(opts.trash, crate::TrashFilter::TrashOnly);
        assert_eq!(opts.select.as_deref(), Some("id,name"));

        let exprs = parse_filters(&opts.filter, SAMPLE_ALLOWED);
        assert_eq!(exprs.len(), 4);
        assert!(exprs.contains(&FilterExpr::Single(FieldCondition {
            field: "name".to_string(),
            op: FilterOp::Contains("Acme".to_string()),
        })));
        assert!(exprs.contains(&FilterExpr::Single(FieldCondition {
            field: "dailyQuota".to_string(),
            op: FilterOp::Gte("1000".to_string()),
        })));
        assert!(exprs.contains(&FilterExpr::Or(vec![
            FieldCondition {
                field: "status".to_string(),
                op: FilterOp::Contains("active".to_string()),
            },
            FieldCondition {
                field: "status".to_string(),
                op: FilterOp::Contains("suspended".to_string()),
            },
        ])));
    }

    #[test]
    fn ignores_unknown_filter_fields_and_applies_sort_fallback() {
        let mut filters = BTreeMap::new();
        filters.insert("unknownCol".to_string(), "evil".to_string());
        assert!(parse_filters(&filters, SAMPLE_ALLOWED).is_empty());

        let fallback = parse_sort(None, SAMPLE_ALLOWED);
        assert_eq!(fallback.len(), 2);
        assert_eq!(fallback[0].db_column, "created_at");
        assert_eq!(fallback[0].direction, SortDirection::Desc);
        assert_eq!(fallback[1].db_column, "id");
        assert_eq!(fallback[1].direction, SortDirection::Desc);

        let custom = parse_sort(Some("-dailyQuota,name"), SAMPLE_ALLOWED);
        assert_eq!(custom.len(), 3);
        assert_eq!(custom[0].db_column, "daily_quota");
        assert_eq!(custom[0].direction, SortDirection::Desc);
        assert_eq!(custom[1].db_column, "name");
        assert_eq!(custom[1].direction, SortDirection::Asc);
        assert_eq!(custom[2].db_column, "id");
    }

    #[test]
    fn shapes_json_with_include_exclude_nested_and_envelope() {
        let envelope = json!({
            "tenants": [
                {
                    "id": "1",
                    "name": "Acme",
                    "slug": "acme",
                    "extra": { "region": "eu", "secret": "hidden" }
                }
            ],
            "meta": { "total": 1 }
        });

        let included = shape_json(envelope.clone(), "id,name,extra.region");
        assert_eq!(
            included,
            json!({
                "tenants": [
                    {
                        "id": "1",
                        "name": "Acme",
                        "extra": { "region": "eu" }
                    }
                ],
                "meta": { "total": 1 }
            })
        );

        let excluded = shape_json(envelope, "-slug,-extra.secret");
        assert_eq!(
            excluded,
            json!({
                "tenants": [
                    {
                        "id": "1",
                        "name": "Acme",
                        "extra": { "region": "eu" }
                    }
                ],
                "meta": { "total": 1 }
            })
        );
    }
}
