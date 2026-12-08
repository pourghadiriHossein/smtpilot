use std::sync::Arc;

use serde::Serialize;

use smtpilot_domain::{AppError, MediaRepository, ObjectStorage};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaCleanupReport {
    pub scanned: usize,
    pub files_deleted: usize,
    pub records_hard_deleted: usize,
    pub errors: usize,
}

/// Periodically removes orphaned files and hard-deletes soft-deleted `media` rows.
#[derive(Clone)]
pub struct MediaCleanupService {
    media: Arc<dyn MediaRepository>,
    storage: Arc<dyn ObjectStorage>,
}

impl MediaCleanupService {
    pub fn new(media: Arc<dyn MediaRepository>, storage: Arc<dyn ObjectStorage>) -> Self {
        Self { media, storage }
    }

    pub async fn purge_soft_deleted_media(&self) -> Result<MediaCleanupReport, AppError> {
        let items = self.media.list_soft_deleted().await?;
        let mut report = MediaCleanupReport {
            scanned: items.len(),
            ..Default::default()
        };

        for item in items {
            let key = item.object_key.trim();
            if !key.is_empty() {
                let delete_res = if item.disk.eq_ignore_ascii_case("s3") {
                    self.storage.delete_object(key).await
                } else {
                    self.storage.delete_local(key).await
                };
                match delete_res {
                    Ok(true) => report.files_deleted += 1,
                    Ok(false) => {}
                    Err(err) => {
                        tracing::warn!(
                            media_id = %item.id,
                            disk = %item.disk,
                            object_key = %key,
                            error = %err,
                            "Skipping hard delete because media file cleanup failed"
                        );
                        report.errors += 1;
                        continue;
                    }
                }
            }

            match self.media.hard_delete(item.id).await {
                Ok(true) => report.records_hard_deleted += 1,
                Ok(false) => {}
                Err(err) => {
                    tracing::warn!(
                        media_id = %item.id,
                        error = %err,
                        "Failed to hard-delete soft-deleted media record"
                    );
                    report.errors += 1;
                }
            }
        }

        Ok(report)
    }
}
