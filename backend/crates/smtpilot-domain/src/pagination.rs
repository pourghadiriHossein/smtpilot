use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum TrashFilter {
    #[default]
    ActiveOnly,
    TrashOnly,
    All,
}

impl TrashFilter {
    pub fn from_query(val: Option<&str>) -> Self {
        match val.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
            Some("true") | Some("1") => Self::TrashOnly,
            Some("all") | Some("with") | Some("*") => Self::All,
            _ => Self::ActiveOnly,
        }
    }

    pub fn matches(&self, is_deleted: bool) -> bool {
        match self {
            Self::ActiveOnly => !is_deleted,
            Self::TrashOnly => is_deleted,
            Self::All => true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaginationMeta {
    pub total: usize,
    pub per_page: usize,
    pub current_page: usize,
    pub last_page: usize,
    pub from: usize,
    pub to: usize,
}

pub fn paginate_slice<T: Clone>(items: Vec<T>, page: usize, per_page: usize) -> (Vec<T>, PaginationMeta) {
    let per_page = per_page.clamp(1, 100);
    let page = page.max(1);
    let total = items.len();
    let last_page = if total == 0 { 1 } else { total.div_ceil(per_page) };
    let current_page = page.min(last_page);
    let start = (current_page - 1) * per_page;

    if total == 0 || start >= total {
        return (
            Vec::new(),
            PaginationMeta {
                total,
                per_page,
                current_page,
                last_page,
                from: 0,
                to: 0,
            },
        );
    }

    let end = (start + per_page).min(total);
    let slice = items[start..end].to_vec();
    (
        slice,
        PaginationMeta {
            total,
            per_page,
            current_page,
            last_page,
            from: start + 1,
            to: end,
        },
    )
}
