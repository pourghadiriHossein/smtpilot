use serde::{Deserialize, Serialize};

use crate::pagination::{paginate_slice, PaginationMeta};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PagedResult<T> {
    pub data: Vec<T>,
    pub meta: PaginationMeta,
}

impl<T: Clone> PagedResult<T> {
    pub fn from_slice(items: Vec<T>, page: usize, per_page: usize) -> Self {
        let (data, meta) = paginate_slice(items, page, per_page);
        Self { data, meta }
    }
}

impl<T> PagedResult<T> {
    pub fn new(data: Vec<T>, total: usize, page: usize, per_page: usize) -> Self {
        let per_page = per_page.clamp(1, 100);
        let page = page.max(1);
        let last_page = if total == 0 {
            1
        } else {
            total.div_ceil(per_page)
        };
        let current_page = page.min(last_page);
        let start = (current_page - 1) * per_page;
        let (from, to) = if total == 0 || data.is_empty() {
            (0, 0)
        } else {
            (start + 1, start + data.len())
        };

        Self {
            data,
            meta: PaginationMeta {
                total,
                per_page,
                current_page,
                last_page,
                from,
                to,
            },
        }
    }
}
