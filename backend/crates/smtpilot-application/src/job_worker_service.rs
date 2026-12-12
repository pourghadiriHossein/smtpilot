use std::sync::Arc;

use chrono::{Duration, Utc};
use uuid::Uuid;

use smtpilot_domain::{
    AppError, JobQueueRepository, MailLogRepository, NotificationRepository, QueueJob,
    ServerRepository, UserRepository,
};

use crate::asset_service::AssetService;
use crate::email_templates::render_notification_email;
use crate::server_mail_service::ServerMailService;

pub struct JobWorkerService {
    jobs: Arc<dyn JobQueueRepository>,
    notifications: Arc<dyn NotificationRepository>,
    users: Arc<dyn UserRepository>,
    servers: Arc<dyn ServerRepository>,
    server_mail: Arc<ServerMailService>,
    asset: Arc<AssetService>,
    mail_logs: Arc<dyn MailLogRepository>,
}

impl JobWorkerService {
    pub fn new(
        jobs: Arc<dyn JobQueueRepository>,
        notifications: Arc<dyn NotificationRepository>,
        users: Arc<dyn UserRepository>,
        servers: Arc<dyn ServerRepository>,
        server_mail: Arc<ServerMailService>,
        asset: Arc<AssetService>,
        mail_logs: Arc<dyn MailLogRepository>,
    ) -> Self {
        Self {
            jobs,
            notifications,
            users,
            servers,
            server_mail,
            asset,
            mail_logs,
        }
    }

    pub async fn process_next(&self, queue: &str, worker_id: &str) -> Result<bool, AppError> {
        let Some(job) = self.jobs.claim_next(queue, worker_id).await? else {
            return Ok(false);
        };

        let outcome = self.execute_job(&job).await;
        match outcome {
            Ok(()) => {
                self.jobs.mark_completed(job.id).await?;
            }
            Err(err) => {
                let backoff_secs = 30_i64.saturating_mul(2_i64.saturating_pow((job.attempts.max(1) - 1) as u32));
                let retry_at = Some(Utc::now() + Duration::seconds(backoff_secs.min(3600)));
                let _ = self
                    .jobs
                    .mark_failed(job.id, &err.to_string(), retry_at)
                    .await;
            }
        }
        Ok(true)
    }

    pub async fn drain_queue(&self, queue: &str, worker_id: &str, limit: usize) -> Result<usize, AppError> {
        let mut processed = 0usize;
        for _ in 0..limit {
            if !self.process_next(queue, worker_id).await? {
                break;
            }
            processed += 1;
        }
        Ok(processed)
    }

    async fn execute_job(&self, job: &QueueJob) -> Result<(), AppError> {
        match job.job_type.as_str() {
            "send_notification_email" => self.handle_send_notification_email(job).await,
            "reconcile_held_pilo" => {
                let cutoff = Utc::now() - Duration::minutes(5);
                let _ = self
                    .asset
                    .reconcile_stale_held_pilo(self.mail_logs.as_ref(), cutoff)
                    .await?;
                Ok(())
            }
            _ => Err(AppError::Internal(format!(
                "Unsupported job type '{}'.",
                job.job_type
            ))),
        }
    }

    async fn handle_send_notification_email(&self, job: &QueueJob) -> Result<(), AppError> {
        let notification_id = job
            .payload
            .get("notificationId")
            .and_then(|v| v.as_str())
            .and_then(|s| Uuid::parse_str(s).ok())
            .ok_or_else(|| {
                AppError::Internal("Missing notificationId in send_notification_email job.".to_string())
            })?;

        let Some(mut notification) = self.notifications.find_by_id(notification_id).await? else {
            return Ok(());
        };
        if notification.email_dispatched_at.is_some() {
            return Ok(());
        }

        let Some(user) = self.users.find_active_by_id(notification.user_id).await? else {
            return Ok(());
        };
        let Some(email) = user
            .email
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_lowercase)
        else {
            return Ok(());
        };

        let domain = self
            .servers
            .get_active()
            .await
            .ok()
            .flatten()
            .and_then(|s| s.domain)
            .unwrap_or_else(|| "smtpilot.local".to_string());

        let rendered = render_notification_email(
            user.preferred_language,
            &domain,
            &notification.title,
            &notification.body,
        );

        let sent = self
            .server_mail
            .send_system_email(
                &email,
                &rendered.subject,
                Some(rendered.html),
                Some(rendered.text),
            )
            .await?;

        if sent.is_some() {
            let now = Utc::now();
            notification.email_dispatched_at = Some(now);
            notification.updated_at = now;
            self.notifications.save(notification).await?;
        }
        Ok(())
    }
}
