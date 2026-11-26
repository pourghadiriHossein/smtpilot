use serde::{Deserialize, Deserializer};
use std::collections::BTreeMap;

/// Tri-state partial update wrapper matching ICOT `PatchField<T>` semantics:
/// - `Unspecified`: key omitted from JSON payload -> no change, no validation
/// - `Null`: key explicitly set to `null` -> clear nullable field or 422 on required field
/// - `Value(T)`: key set to a value -> validate and update only if different
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum PatchField<T> {
    #[default]
    Unspecified,
    Null,
    Value(T),
}

impl<T> PatchField<T> {
    pub fn is_specified(&self) -> bool {
        !matches!(self, PatchField::Unspecified)
    }

    pub fn is_null(&self) -> bool {
        matches!(self, PatchField::Null)
    }

    pub fn has_value(&self) -> bool {
        matches!(self, PatchField::Value(_))
    }

    pub fn as_ref(&self) -> Option<&T> {
        match self {
            PatchField::Value(v) => Some(v),
            _ => None,
        }
    }
}

impl<'de, T> Deserialize<'de> for PatchField<T>
where
    T: Deserialize<'de>,
{
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let opt = Option::<T>::deserialize(deserializer)?;
        Ok(match opt {
            Some(v) => PatchField::Value(v),
            None => PatchField::Null,
        })
    }
}

/// Validates that a `PatchField<T>` is not explicitly `null` when the field is required.
pub fn validate_not_null_when_specified<T>(
    field: &PatchField<T>,
    field_name: &str,
    errors: &mut BTreeMap<String, Vec<String>>,
) {
    if field.is_null() {
        errors
            .entry(field_name.to_string())
            .or_default()
            .push(format!("{} cannot be null.", field_name));
    }
}

/// Applies a required field update. Returns `true` only if the stored value changed.
pub fn apply_required<T: PartialEq + Clone>(
    target: &mut T,
    patch: &PatchField<T>,
) -> bool {
    match patch {
        PatchField::Value(new_val) if target != new_val => {
            *target = new_val.clone();
            true
        }
        _ => false,
    }
}

/// Applies a nullable field update. Returns `true` only if the stored value changed.
pub fn apply_nullable<T: PartialEq + Clone>(
    target: &mut Option<T>,
    patch: &PatchField<T>,
) -> bool {
    match patch {
        PatchField::Unspecified => false,
        PatchField::Null => {
            if target.is_some() {
                *target = None;
                true
            } else {
                false
            }
        }
        PatchField::Value(new_val) => {
            if target.as_ref() != Some(new_val) {
                *target = Some(new_val.clone());
                true
            } else {
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct SamplePatchDto {
        #[serde(default)]
        name: PatchField<String>,
        #[serde(default)]
        description: PatchField<String>,
    }

    #[test]
    fn deserializes_three_states_accurately() {
        let missing: SamplePatchDto = serde_json::from_str("{}").unwrap();
        assert_eq!(missing.name, PatchField::Unspecified);
        assert_eq!(missing.description, PatchField::Unspecified);

        let null_desc: SamplePatchDto =
            serde_json::from_str(r#"{"name":"Alpha","description":null}"#).unwrap();
        assert_eq!(null_desc.name, PatchField::Value("Alpha".to_string()));
        assert_eq!(null_desc.description, PatchField::Null);
    }

    #[test]
    fn apply_helpers_detect_noop_changes() {
        let mut name = "Alpha".to_string();
        let mut desc = Some("Hello".to_string());

        assert!(!apply_required(&mut name, &PatchField::Value("Alpha".to_string())));
        assert!(!apply_nullable(&mut desc, &PatchField::Unspecified));
        assert!(apply_nullable(&mut desc, &PatchField::Null));
        assert_eq!(desc, None);
        assert!(!apply_nullable(&mut desc, &PatchField::Null));
    }
}
