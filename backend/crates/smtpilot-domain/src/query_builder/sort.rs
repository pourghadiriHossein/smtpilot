use super::filter::{find_allowed, AllowedField};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortDirection {
    Asc,
    Desc,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SortSpec {
    pub db_column: &'static str,
    pub api_name: &'static str,
    pub direction: SortDirection,
}

pub fn parse_sort(sort_query: Option<&str>, allowed: &[AllowedField]) -> Vec<SortSpec> {
    let mut specs = Vec::new();
    let id_field = find_allowed(allowed, "id");

    if let Some(raw) = sort_query {
        for part in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            let (dir, name) = if let Some(stripped) = part.strip_prefix('-') {
                (SortDirection::Desc, stripped.trim())
            } else {
                (SortDirection::Asc, part)
            };
            if let Some(af) = find_allowed(allowed, name) {
                if !specs.iter().any(|s: &SortSpec| s.db_column == af.db_column) {
                    specs.push(SortSpec {
                        db_column: af.db_column,
                        api_name: af.api_name,
                        direction: dir,
                    });
                }
            }
        }
    }

    if !specs.is_empty() {
        if let Some(id_af) = id_field {
            if !specs.iter().any(|s| s.db_column == id_af.db_column) {
                specs.push(SortSpec {
                    db_column: id_af.db_column,
                    api_name: id_af.api_name,
                    direction: SortDirection::Desc,
                });
            }
        }
        return specs;
    }

    if let Some(created_af) = find_allowed(allowed, "createdAt") {
        specs.push(SortSpec {
            db_column: created_af.db_column,
            api_name: created_af.api_name,
            direction: SortDirection::Desc,
        });
    }
    if let Some(id_af) = id_field {
        specs.push(SortSpec {
            db_column: id_af.db_column,
            api_name: id_af.api_name,
            direction: SortDirection::Desc,
        });
    }
    if specs.is_empty() {
        if let Some(first) = allowed.first() {
            specs.push(SortSpec {
                db_column: first.db_column,
                api_name: first.api_name,
                direction: SortDirection::Asc,
            });
        }
    }

    specs
}
