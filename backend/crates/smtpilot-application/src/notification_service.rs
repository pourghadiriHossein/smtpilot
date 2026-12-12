use std::sync::Arc;

use chrono::Utc;
use serde_json::json;
use uuid::Uuid;

use smtpilot_domain::{
    AppError, JobQueueRepository, JobStatus, Notification, NotificationRepository, QueueJob,
    TrashFilter, UserRepository,
};

pub struct NotificationService {
    notifications: Arc<dyn NotificationRepository>,
    jobs: Arc<dyn JobQueueRepository>,
    users: Arc<dyn UserRepository>,
}

impl NotificationService {
    pub fn new(
        notifications: Arc<dyn NotificationRepository>,
        jobs: Arc<dyn JobQueueRepository>,
        users: Arc<dyn UserRepository>,
    ) -> Self {
        Self {
            notifications,
            jobs,
            users,
        }
    }

    pub async fn notify_user(
        &self,
        user_id: Uuid,
        notification_type: &str,
        title: &str,
        body: &str,
        meta: serde_json::Value,
    ) -> Result<Notification, AppError> {
        let user_exists = self.users.find_active_by_id(user_id).await?.is_some();
        if !user_exists {
            return Err(AppError::NotFound("User".to_string()));
        }

        let clean_title = title.trim();
        if clean_title.is_empty() {
            return Err(AppError::validation_single(
                "title",
                "Notification title is required.",
            ));
        }
        let clean_body = body.trim();
        if clean_body.is_empty() {
            return Err(AppError::validation_single(
                "body",
                "Notification body is required.",
            ));
        }
        let clean_type = notification_type.trim();
        let ntype = if clean_type.is_empty() {
            "general"
        } else {
            clean_type
        };

        let now = Utc::now();
        let notification = Notification {
            id: Uuid::new_v4(),
            user_id,
            notification_type: ntype.to_string(),
            title: clean_title.to_string(),
            body: clean_body.to_string(),
            is_read: false,
            read_at: None,
            email_dispatched_at: None,
            meta,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };
        let saved = self.notifications.save(notification).await?;

        let job = QueueJob {
            id: Uuid::new_v4(),
            queue: "notifications".to_string(),
            job_type: "send_notification_email".to_string(),
            payload: json!({
                "notificationId": saved.id,
                "userId": saved.user_id,
            }),
            status: JobStatus::Pending,
            attempts: 0,
            max_attempts: 5,
            available_at: now,
            locked_at: None,
            locked_by: None,
            completed_at: None,
            last_error: None,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };
        let _ = self.jobs.enqueue(job).await?;

        Ok(saved)
    }

    pub async fn list_for_user(
        &self,
        user_id: Option<Uuid>,
        unread_only: bool,
        trash: TrashFilter,
    ) -> Result<Vec<Notification>, AppError> {
        self.notifications
            .list_for_user(user_id, unread_only, trash)
            .await
    }

    pub async fn count_unread(&self, user_id: Uuid) -> Result<i64, AppError> {
        self.notifications.count_unread(user_id).await
    }

    pub async fn mark_read(
        &self,
        owner_user_id: Option<Uuid>,
        id: Uuid,
    ) -> Result<Notification, AppError> {
        let mut notification = self
            .notifications
            .find_by_id(id)
            .await?
            .ok_or_else(|| AppError::NotFound("Notification".to_string()))?;

        if let Some(uid) = owner_user_id {
            if notification.user_id != uid {
                return Err(AppError::NotFound("Notification".to_string()));
            }
        }

        if notification.is_read {
            return Ok(notification);
        }

        let now = Utc::now();
        notification.is_read = true;
        if notification.read_at.is_none() {
            notification.read_at = Some(now);
        }
        notification.updated_at = now;
        self.notifications.save(notification).await
    }

    pub async fn mark_all_read(&self, user_id: Uuid) -> Result<u64, AppError> {
        self.notifications.mark_all_read(user_id).await
    }
}
