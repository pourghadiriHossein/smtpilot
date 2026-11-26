use smtpilot_domain::AppError;

/// Enforces the mandatory DELETE Dependency Conflict Guard:
/// collects active dependent table names and returns `AppError::DependencyConflict` (HTTP 409)
/// if any active child records exist.
pub struct DeletionDependencyGuard;

impl DeletionDependencyGuard {
    pub fn throw_if_has_dependencies(checks: Vec<(&str, usize)>) -> Result<(), AppError> {
        let dependent_tables: Vec<String> = checks
            .into_iter()
            .filter(|(_, count)| *count > 0)
            .map(|(table, _)| table.to_string())
            .collect();

        if dependent_tables.is_empty() {
            Ok(())
        } else {
            Err(AppError::DependencyConflict { dependent_tables })
        }
    }
}
