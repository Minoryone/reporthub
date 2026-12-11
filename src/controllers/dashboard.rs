//! Halaman Dashboard (pengganti DashboardController).
use axum::extract::State;
use axum_extra::extract::cookie::CookieJar;
use chrono::{Datelike, Days, Utc, Weekday};
use loco_rs::prelude::*;
use sea_orm::EntityTrait;
use serde_json::json;

use super::common::*;
use crate::models::_entities::reports;

fn hari(w: Weekday) -> &'static str {
    match w {
        Weekday::Mon => "Sen",
        Weekday::Tue => "Sel",
        Weekday::Wed => "Rab",
        Weekday::Thu => "Kam",
        Weekday::Fri => "Jum",
        Weekday::Sat => "Sab",
        Weekday::Sun => "Min",
    }
}

async fn index(
    ViewEngine(v): ViewEngine<TeraView>,
    State(ctx): State<AppContext>,
    jar: CookieJar,
) -> Result<Response> {
    let Some(user) = current_user(&ctx, &jar).await else {
        return Ok(redirect_login());
    };
    let (jar, csrf_token) = csrf(jar);

    let all = reports::Entity::find().all(&ctx.db).await?;

    let today = Utc::now().with_timezone(&wib()).date_naive();
    let raw: Vec<(String, usize)> = (0..7u64)
        .rev()
        .map(|i| {
            let d = today - Days::new(i);
            let count = all
                .iter()
                .filter(|r| r.created_at.with_timezone(&wib()).date_naive() == d)
                .count();
            (format!("{} {}", hari(d.weekday()), d.day()), count)
        })
        .collect();

    // Tinggi batang maksimal 85% supaya angkanya muat di atas batang.
    let max = raw.iter().map(|(_, c)| *c).max().unwrap_or(0).max(1);
    let bars: Vec<_> = raw
        .iter()
        .map(|(label, count)| {
            json!({
                "label": label,
                "count": count,
                "pct": (*count as f64 / max as f64 * 85.0).round() as i64,
            })
        })
        .collect();

    let total = all.len();
    let done = all.iter().filter(|r| r.completed_at.is_some()).count();
    let done_pct = if total > 0 {
        (done as f64 / total as f64 * 100.0).round() as i64
    } else {
        0
    };

    let page = format::render().view(
        &v,
        "dashboard.html",
        json!({
            "active": "dashboard",
            "user_name": user.name,
            "csrf": csrf_token,
            "bars": bars,
            "stats": { "total": total, "done": done, "pending": total - done, "done_pct": done_pct },
        }),
    )?;
    Ok((jar, page).into_response())
}

pub fn routes() -> Routes {
    Routes::new().add("/", get(index))
}
