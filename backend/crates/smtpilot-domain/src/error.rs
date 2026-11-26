use std::collections::BTreeMap;
use thiserror::Error;

/// Domain-level error enum mapped to standardized HTTP status codes in `smtpilot-api`.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("Unauthorized: {0}")]
    Unauthorized(String),

    #[error("Forbidden: {0}")]
    Forbidden(String),

    #[error("{0} not found.")]
    NotFound(String),

    #[error("One or more validation errors occurred.")]
    Validation(BTreeMap<String, Vec<String>>),

    #[error("Cannot delete this record because it is referenced by active records in dependent tables.")]
    DependencyConflict { dependent_tables: Vec<String> },

    #[error("Quota exceeded: {0}")]
    QuotaExceeded(String),

    #[error("Conflict: {0}")]
    Conflict(String),

    #[error("Internal error: {0}")]
    Internal(String),
}

impl AppError {
    pub fn validation_single(field: impl Into<String>, message: impl Into<String>) -> Self {
        let mut map = BTreeMap::new();
        map.insert(field.into(), vec![message.into()]);
        Self::Validation(map)
    }
}
