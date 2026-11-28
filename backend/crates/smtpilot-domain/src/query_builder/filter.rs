use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldType {
    String,
    Int,
    Bool,
    Uuid,
    DateTime,
}

#[derive(Debug, Clone, Copy)]
pub struct AllowedField {
    pub api_name: &'static str,
    pub db_column: &'static str,
    pub field_type: FieldType,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilterOp {
    Eq(String),
    Ne(String),
    Gt(String),
    Gte(String),
    Lt(String),
    Lte(String),
    Contains(String),
    In(Vec<String>),
    NotIn(Vec<String>),
    IsNull,
    IsNotNull,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldCondition {
    pub field: String,
    pub op: FilterOp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilterExpr {
    Single(FieldCondition),
    Or(Vec<FieldCondition>),
}

pub fn parse_filters(filters: &BTreeMap<String, String>, allowed: &[AllowedField]) -> Vec<FilterExpr> {
    let mut exprs = Vec::new();

    for (raw_key, raw_val) in filters {
        let key = raw_key.trim();
        let val = raw_val.trim();
        if key.is_empty() || val.is_empty() {
            continue;
        }

        if key.eq_ignore_ascii_case("$or") {
            let mut or_conds = Vec::new();
            for term in val.split('|').map(str::trim).filter(|s| !s.is_empty()) {
                if let Some((field_part, cond_val)) = term.split_once(':') {
                    let field_key = field_part.trim();
                    let cond_val = cond_val.trim();
                    if let Some(af) = find_allowed(allowed, field_key) {
                        if let Some(op) = parse_single_op(cond_val, af.field_type) {
                            or_conds.push(FieldCondition {
                                field: af.api_name.to_string(),
                                op,
                            });
                        }
                    }
                }
            }
            if !or_conds.is_empty() {
                exprs.push(FilterExpr::Or(or_conds));
            }
            continue;
        }

        let Some(af) = find_allowed(allowed, key) else {
            continue;
        };

        let lower = val.to_ascii_lowercase();
        if val.contains('|') && !lower.starts_with("in:") && !lower.starts_with("nin:") {
            let mut or_conds = Vec::new();
            for term in val.split('|').map(str::trim).filter(|s| !s.is_empty()) {
                if let Some(op) = parse_single_op(term, af.field_type) {
                    or_conds.push(FieldCondition {
                        field: af.api_name.to_string(),
                        op,
                    });
                }
            }
            if or_conds.len() == 1 {
                exprs.push(FilterExpr::Single(or_conds.remove(0)));
            } else if !or_conds.is_empty() {
                exprs.push(FilterExpr::Or(or_conds));
            }
            continue;
        }

        if let Some(op) = parse_single_op(val, af.field_type) {
            exprs.push(FilterExpr::Single(FieldCondition {
                field: af.api_name.to_string(),
                op,
            }));
        }
    }

    exprs
}

pub fn find_allowed<'a>(allowed: &'a [AllowedField], api_name: &str) -> Option<&'a AllowedField> {
    allowed
        .iter()
        .find(|f| f.api_name.eq_ignore_ascii_case(api_name))
}

fn parse_single_op(raw: &str, field_type: FieldType) -> Option<FilterOp> {
    let val = raw.trim();
    if val.is_empty() {
        return None;
    }

    let lower = val.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("in:") {
        let _ = rest;
        let items: Vec<String> = val[3..]
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();
        return if items.is_empty() {
            None
        } else {
            Some(FilterOp::In(items))
        };
    }

    if lower.starts_with("nin:") {
        let items: Vec<String> = val[4..]
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();
        return if items.is_empty() {
            None
        } else {
            Some(FilterOp::NotIn(items))
        };
    }

    let (op_str, clean) = if let Some(r) = val.strip_prefix(">=") {
        (">=", r.trim())
    } else if let Some(r) = val.strip_prefix("<=") {
        ("<=", r.trim())
    } else if let Some(r) = val.strip_prefix("!=") {
        ("!=", r.trim())
    } else if let Some(r) = val.strip_prefix("!>") {
        ("<=", r.trim())
    } else if let Some(r) = val.strip_prefix("!<") {
        (">=", r.trim())
    } else if let Some(r) = val.strip_prefix('>') {
        (">", r.trim())
    } else if let Some(r) = val.strip_prefix('<') {
        ("<", r.trim())
    } else if let Some(r) = val.strip_prefix('!') {
        ("!=", r.trim())
    } else if let Some(r) = val.strip_prefix("==") {
        ("==", r.trim())
    } else if let Some(r) = val.strip_prefix('=') {
        ("==", r.trim())
    } else {
        ("default", val)
    };

    if clean.eq_ignore_ascii_case("null") {
        return Some(if op_str == "!=" {
            FilterOp::IsNotNull
        } else {
            FilterOp::IsNull
        });
    }

    match op_str {
        ">=" => Some(FilterOp::Gte(clean.to_string())),
        "<=" => Some(FilterOp::Lte(clean.to_string())),
        ">" => Some(FilterOp::Gt(clean.to_string())),
        "<" => Some(FilterOp::Lt(clean.to_string())),
        "!=" => Some(FilterOp::Ne(clean.to_string())),
        "==" => Some(FilterOp::Eq(clean.to_string())),
        _ => match field_type {
            FieldType::String => Some(FilterOp::Contains(clean.to_string())),
            _ => Some(FilterOp::Eq(clean.to_string())),
        },
    }
}
