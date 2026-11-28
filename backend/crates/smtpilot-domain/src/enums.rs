use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PlatformService {
    Ags,
    Mail,
}

impl PlatformService {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Ags => "ags",
            Self::Mail => "mail",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "ags" => Some(Self::Ags),
            "mail" => Some(Self::Mail),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UserStatus {
    Active,
    Inactive,
}

impl UserStatus {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Inactive => "inactive",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "active" => Some(Self::Active),
            "inactive" => Some(Self::Inactive),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn platform_service_round_trip_and_json() {
        for svc in [PlatformService::Ags, PlatformService::Mail] {
            assert_eq!(PlatformService::parse(svc.as_str()), Some(svc));
        }
        assert_eq!(PlatformService::parse("unknown"), None);
        assert_eq!(serde_json::to_string(&PlatformService::Ags).unwrap(), "\"ags\"");
        assert_eq!(serde_json::to_string(&PlatformService::Mail).unwrap(), "\"mail\"");
    }

    #[test]
    fn user_status_round_trip_and_json() {
        for status in [UserStatus::Active, UserStatus::Inactive] {
            assert_eq!(UserStatus::parse(status.as_str()), Some(status));
        }
        assert_eq!(UserStatus::parse("suspended"), None);
        assert_eq!(serde_json::to_string(&UserStatus::Active).unwrap(), "\"active\"");
        assert_eq!(serde_json::to_string(&UserStatus::Inactive).unwrap(), "\"inactive\"");
    }
}
