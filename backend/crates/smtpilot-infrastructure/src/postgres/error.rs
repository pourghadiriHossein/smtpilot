use smtpilot_domain::AppError;

pub(crate) fn map_db_error(err: sqlx::Error) -> AppError {
    if let sqlx::Error::Database(ref db_err) = err {
        let code = db_err.code();
        let code_str = code.as_deref().unwrap_or("");
        let constraint = db_err.constraint().unwrap_or("unknown");
        match code_str {
            "23505" => {
                return AppError::Conflict(format!(
                    "Duplicate value violates unique constraint '{}'.",
                    constraint
                ));
            }
            "23503" => {
                return AppError::validation_single(
                    "reference",
                    "Referenced record does not exist.",
                );
            }
            "23514" => {
                return AppError::validation_single(
                    "record",
                    format!("Value violates constraint '{}'.", constraint),
                );
            }
            _ => {}
        }
    }
    tracing::error!(error = %err, "PostgreSQL query failed");
    AppError::Internal("Database error.".to_string())
}
