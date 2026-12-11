//! Email ke admin saat ada report baru (pengganti ReportSubmitted).
use include_dir::{include_dir, Dir};
use loco_rs::{
    mailer::{Args, Mailer},
    prelude::*,
};
use serde_json::json;

use crate::{controllers::common::Settings, models::_entities::reports};

static SUBMITTED: Dir<'_> = include_dir!("src/mailers/report/submitted");

pub struct ReportMailer;
impl Mailer for ReportMailer {}

impl ReportMailer {
    pub async fn send_submitted(
        ctx: &AppContext,
        cfg: &Settings,
        report: &reports::Model,
        sender_name: &str,
    ) -> Result<()> {
        let from = (!cfg.mail_from.is_empty()).then(|| cfg.mail_from.clone());
        // Admin cukup klik "Balas" untuk menjawab pelapor.
        Self::mail_template(
            ctx,
            &SUBMITTED,
            Args {
                from,
                to: cfg.admin_email.clone(),
                reply_to: report.email.clone(),
                locals: json!({
                    "sender": sender_name,
                    "name": report.name,
                    "email": report.email,
                    "website": report.website,
                    "title": report.title,
                    "priority": report.priority,
                    "description": report.description,
                }),
                ..Default::default()
            },
        )
        .await?;
        Ok(())
    }
}
