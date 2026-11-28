use chrono::{DateTime, Utc};
use sqlx::{Postgres, QueryBuilder};
use uuid::Uuid;

use smtpilot_domain::{
    find_allowed, AllowedField, AppError, FieldCondition, FieldType, FilterExpr, FilterOp,
    SortDirection, SortSpec, TrashFilter,
};

pub fn apply_trash_filter(qb: &mut QueryBuilder<'_, Postgres>, trash: TrashFilter) {
    match trash {
        TrashFilter::ActiveOnly => {
            qb.push("deleted_at IS NULL");
        }
        TrashFilter::TrashOnly => {
            qb.push("deleted_at IS NOT NULL");
        }
        TrashFilter::All => {
            qb.push("TRUE");
        }
    }
}

pub fn apply_filters(
    qb: &mut QueryBuilder<'_, Postgres>,
    exprs: &[FilterExpr],
    allowed: &[AllowedField],
) -> Result<(), AppError> {
    for expr in exprs {
        match expr {
            FilterExpr::Single(cond) => {
                qb.push(" AND ");
                push_condition(qb, cond, allowed)?;
            }
            FilterExpr::Or(conds) if !conds.is_empty() => {
                qb.push(" AND (");
                for (idx, cond) in conds.iter().enumerate() {
                    if idx > 0 {
                        qb.push(" OR ");
                    }
                    push_condition(qb, cond, allowed)?;
                }
                qb.push(")");
            }
            FilterExpr::Or(_) => {}
        }
    }
    Ok(())
}

pub fn apply_sort(qb: &mut QueryBuilder<'_, Postgres>, sorts: &[SortSpec]) {
    if sorts.is_empty() {
        return;
    }
    qb.push(" ORDER BY ");
    for (idx, spec) in sorts.iter().enumerate() {
        if idx > 0 {
            qb.push(", ");
        }
        qb.push(spec.db_column);
        match spec.direction {
            SortDirection::Asc => qb.push(" ASC"),
            SortDirection::Desc => qb.push(" DESC"),
        };
    }
}

pub fn apply_pagination(qb: &mut QueryBuilder<'_, Postgres>, page: usize, per_page: usize) {
    let per_page = per_page.clamp(1, 100);
    let page = page.max(1);
    let offset = (page - 1) * per_page;
    qb.push(" LIMIT ");
    qb.push_bind(per_page as i64);
    qb.push(" OFFSET ");
    qb.push_bind(offset as i64);
}

fn push_condition(
    qb: &mut QueryBuilder<'_, Postgres>,
    cond: &FieldCondition,
    allowed: &[AllowedField],
) -> Result<(), AppError> {
    let af = find_allowed(allowed, &cond.field)
        .ok_or_else(|| AppError::validation_single("filter", "Unknown filter field."))?;

    match &cond.op {
        FilterOp::IsNull => {
            qb.push(af.db_column);
            qb.push(" IS NULL");
        }
        FilterOp::IsNotNull => {
            qb.push(af.db_column);
            qb.push(" IS NOT NULL");
        }
        FilterOp::Contains(val) => {
            qb.push(af.db_column);
            qb.push(" ILIKE ");
            qb.push_bind(format!("%{}%", val));
        }
        FilterOp::In(vals) => {
            qb.push(af.db_column);
            qb.push(" IN (");
            for (idx, v) in vals.iter().enumerate() {
                if idx > 0 {
                    qb.push(", ");
                }
                push_typed_bind(qb, af.field_type, v, &cond.field)?;
            }
            qb.push(")");
        }
        FilterOp::NotIn(vals) => {
            qb.push(af.db_column);
            qb.push(" NOT IN (");
            for (idx, v) in vals.iter().enumerate() {
                if idx > 0 {
                    qb.push(", ");
                }
                push_typed_bind(qb, af.field_type, v, &cond.field)?;
            }
            qb.push(")");
        }
        FilterOp::Eq(val) => {
            qb.push(af.db_column);
            qb.push(" = ");
            push_typed_bind(qb, af.field_type, val, &cond.field)?;
        }
        FilterOp::Ne(val) => {
            qb.push(af.db_column);
            qb.push(" <> ");
            push_typed_bind(qb, af.field_type, val, &cond.field)?;
        }
        FilterOp::Gt(val) => {
            qb.push(af.db_column);
            qb.push(" > ");
            push_typed_bind(qb, af.field_type, val, &cond.field)?;
        }
        FilterOp::Gte(val) => {
            qb.push(af.db_column);
            qb.push(" >= ");
            push_typed_bind(qb, af.field_type, val, &cond.field)?;
        }
        FilterOp::Lt(val) => {
            qb.push(af.db_column);
            qb.push(" < ");
            push_typed_bind(qb, af.field_type, val, &cond.field)?;
        }
        FilterOp::Lte(val) => {
            qb.push(af.db_column);
            qb.push(" <= ");
            push_typed_bind(qb, af.field_type, val, &cond.field)?;
        }
    }
    Ok(())
}

fn push_typed_bind(
    qb: &mut QueryBuilder<'_, Postgres>,
    field_type: FieldType,
    raw: &str,
    field_name: &str,
) -> Result<(), AppError> {
    match field_type {
        FieldType::String => {
            qb.push_bind(raw.to_string());
        }
        FieldType::Int => {
            let v: i64 = raw.parse().map_err(|_| {
                AppError::validation_single(field_name, format!("Invalid integer '{}'.", raw))
            })?;
            qb.push_bind(v);
        }
        FieldType::Bool => {
            let v: bool = raw.to_ascii_lowercase().parse().map_err(|_| {
                AppError::validation_single(field_name, format!("Invalid boolean '{}'.", raw))
            })?;
            qb.push_bind(v);
        }
        FieldType::Uuid => {
            let v = Uuid::parse_str(raw).map_err(|_| {
                AppError::validation_single(field_name, format!("Invalid UUID '{}'.", raw))
            })?;
            qb.push_bind(v);
        }
        FieldType::DateTime => {
            let v = DateTime::parse_from_rfc3339(raw)
                .map(|dt| dt.with_timezone(&Utc))
                .map_err(|_| {
                    AppError::validation_single(
                        field_name,
                        format!("Invalid RFC3339 timestamp '{}'.", raw),
                    )
                })?;
            qb.push_bind(v);
        }
    }
    Ok(())
}
