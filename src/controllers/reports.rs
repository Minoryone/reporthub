//! Form Report dan Log Report (pengganti ReportController).
use std::time::Duration;

use axum::{
    extract::{Form, Path, Query, State},
    response::Redirect,
};
use axum::http::StatusCode;
use axum_extra::extract::cookie::CookieJar;
use chrono::Utc;
use loco_rs::prelude::*;
use sea_orm::{
    ActiveModelTrait, EntityTrait, PaginatorTrait, QueryOrder, Set,
};
use serde::Deserialize;
use serde_json::{json, Map, Value};

use super::common::*;
use crate::{mailers::report::ReportMailer, models::_entities::reports};

const PER_PAGE: u64 = 10;
const PRIORITIES: [&str; 3] = ["Rendah", "Sedang", "Tinggi"];

#[derive(Debug, Deserialize)]
struct ReportForm {
    csrf: String,
    website: String,
    name: String,
    email: String,
    title: String,
    priority: String,
    description: String,
}

#[derive(Debug, Deserialize)]
struct CsrfForm {
    csrf: String,
}

#[derive(Debug, Deserialize)]
struct PageQuery {
    page: Option<u64>,
}

fn gmail_ok(email: &str) -> bool {
    let e = email.to_lowercase();
    match e.strip_suffix("@gmail.com") {
        Some(local) => {
            !local.is_empty()
                && local
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || ".%_+-".contains(c))
        }
        None => false,
    }
}

/// Validasi form; mengembalikan peta galat per kolom (kosong = valid).
fn validate(f: &ReportForm, websites: &[String]) -> Map<String, Value> {
    let mut e = Map::new();
    let mut err = |k: &str, m: &str| {
        e.insert(k.to_string(), json!(m));
    };

    if !websites.contains(&f.website) {
        err("website", "Pilihan tidak valid.");
    }

    let name = f.name.trim();
    if name.is_empty() {
        err("name", "Kolom ini wajib diisi.");
    } else if name.chars().count() > 100 {
        err("name", "Maksimal 100 karakter.");
    } else if f.name.contains('\n') || f.name.contains('\r') {
        err("name", "Harus satu baris.");
    }

    let email = f.email.trim();
    if email.is_empty() {
        err("email", "Kolom ini wajib diisi.");
    } else if email.chars().count() > 150 {
        err("email", "Maksimal 150 karakter.");
    } else if !gmail_ok(email) {
        err("email", "Email harus memakai @gmail.com.");
    }

    let title = f.title.trim();
    if title.is_empty() {
        err("title", "Kolom ini wajib diisi.");
    } else if title.chars().count() > 150 {
        err("title", "Maksimal 150 karakter.");
    } else if f.title.contains('\n') || f.title.contains('\r') {
        err("title", "Harus satu baris.");
    }

    if !PRIORITIES.contains(&f.priority.as_str()) {
        err("priority", "Pilihan tidak valid.");
    }

    let n = f.description.trim().chars().count();
    if n == 0 {
        err("description", "Kolom ini wajib diisi.");
    } else if n < 10 {
        err("description", "Minimal 10 karakter.");
    } else if n > 5000 {
        err("description", "Maksimal 5000 karakter.");
    }
    e
}

async fn create_page(
    ViewEngine(v): ViewEngine<TeraView>,
    State(ctx): State<AppContext>,
    jar: CookieJar,
) -> Result<Response> {
    let Some(user) = current_user(&ctx, &jar).await else {
        return Ok(redirect_login());
    };
    let (jar, csrf_token) = csrf(jar);
    let (jar, success, warning) = take_flash(jar);

    let page = format::render().view(
        &v,
        "reports/create.html",
        json!({
            "active": "report",
            "user_name": user.name,
            "csrf": csrf_token,
            "websites": settings(&ctx).websites,
            "old": { "website": "", "name": "", "email": "", "title": "", "priority": "Sedang", "description": "" },
            "errors": {},
            "success": success,
            "warning": warning,
        }),
    )?;
    Ok((jar, page).into_response())
}

async fn store(
    ViewEngine(v): ViewEngine<TeraView>,
    State(ctx): State<AppContext>,
    jar: CookieJar,
    Form(f): Form<ReportForm>,
) -> Result<Response> {
    let Some(user) = current_user(&ctx, &jar).await else {
        return Ok(redirect_login());
    };
    if !csrf_ok(&jar, &f.csrf) {
        return Ok(Redirect::to("/report").into_response());
    }

    // Maksimal 5 report per menit per pengguna.
    let key = format!("report:{}", user.id);
    if hit_count(&key, Duration::from_secs(60)) >= 5 {
        return Ok((StatusCode::TOO_MANY_REQUESTS, "Terlalu banyak report. Coba lagi sebentar.")
            .into_response());
    }

    let cfg = settings(&ctx);
    let errors = validate(&f, &cfg.websites);
    if !errors.is_empty() {
        let (jar, csrf_token) = csrf(jar);
        let page = format::render().view(
            &v,
            "reports/create.html",
            json!({
                "active": "report",
                "user_name": user.name,
                "csrf": csrf_token,
                "websites": cfg.websites,
                "old": {
                    "website": f.website, "name": f.name, "email": f.email, "title": f.title,
                    "priority": f.priority, "description": f.description,
                },
                "errors": errors,
                "success": "",
                "warning": "",
            }),
        )?;
        return Ok((jar, page).into_response());
    }
    record_hit(&key);

    let now = Utc::now().fixed_offset();
    // Disimpan dulu, supaya tidak hilang kalau email gagal terkirim.
    let report = reports::ActiveModel {
        user_id: Set(user.id),
        name: Set(Some(f.name.trim().to_string())),
        email: Set(Some(f.email.trim().to_lowercase())),
        website: Set(f.website.clone()),
        title: Set(f.title.trim().to_string()),
        priority: Set(f.priority.clone()),
        description: Set(f.description.trim().to_string()),
        completed_at: Set(None),
        created_at: Set(now),
        updated_at: Set(now),
        ..Default::default()
    }
    .insert(&ctx.db)
    .await?;

    let flash = match ReportMailer::send_submitted(&ctx, &cfg, &report, &user.name).await {
        Ok(()) => "submitted",
        Err(e) => {
            tracing::error!(error = %e, "gagal mengirim email report");
            "email_failed"
        }
    };
    Ok((set_flash(jar, flash), Redirect::to("/report")).into_response())
}

async fn index(
    ViewEngine(v): ViewEngine<TeraView>,
    State(ctx): State<AppContext>,
    Query(q): Query<PageQuery>,
    jar: CookieJar,
) -> Result<Response> {
    let Some(user) = current_user(&ctx, &jar).await else {
        return Ok(redirect_login());
    };
    let (jar, csrf_token) = csrf(jar);
    let (jar, success, _) = take_flash(jar);

    let page_no = q.page.unwrap_or(1).max(1);
    let paginator = reports::Entity::find()
        .order_by_desc(reports::Column::CreatedAt)
        .paginate(&ctx.db, PER_PAGE);
    let total_pages = paginator.num_pages().await?;
    let rows = paginator.fetch_page(page_no - 1).await?;

    let reports: Vec<_> = rows
        .iter()
        .map(|r| {
            json!({
                "id": r.id,
                "waktu": r.created_at.with_timezone(&wib()).format("%d/%m/%Y %H:%M").to_string(),
                "website": r.website,
                "title": r.title,
                "description": r.description,
                "priority": r.priority,
                "name": r.name,
                "email": r.email,
                "done": r.completed_at.is_some(),
            })
        })
        .collect();

    let page = format::render().view(
        &v,
        "reports/index.html",
        json!({
            "active": "log",
            "user_name": user.name,
            "csrf": csrf_token,
            "reports": reports,
            "success": success,
            "page": page_no,
            "has_prev": page_no > 1,
            "has_next": page_no < total_pages,
        }),
    )?;
    Ok((jar, page).into_response())
}

// Tandai selesai, atau buka lagi kalau sudah selesai.
async fn complete(
    State(ctx): State<AppContext>,
    Path(id): Path<i32>,
    jar: CookieJar,
    Form(f): Form<CsrfForm>,
) -> Result<Response> {
    if current_user(&ctx, &jar).await.is_none() {
        return Ok(redirect_login());
    }
    if !csrf_ok(&jar, &f.csrf) {
        return Ok(Redirect::to("/log-report").into_response());
    }

    let Some(report) = reports::Entity::find_by_id(id).one(&ctx.db).await? else {
        return Err(Error::NotFound);
    };
    let was_done = report.completed_at.is_some();
    let now = Utc::now().fixed_offset();

    let mut am: reports::ActiveModel = report.into();
    am.completed_at = Set(if was_done { None } else { Some(now) });
    am.updated_at = Set(now);
    am.update(&ctx.db).await?;

    let flash = if was_done { "reopened" } else { "done" };
    Ok((set_flash(jar, flash), Redirect::to("/log-report")).into_response())
}

pub fn routes() -> Routes {
    Routes::new()
        .add("/report", get(create_page))
        .add("/report", post(store))
        .add("/log-report", get(index))
        .add("/log-report/{id}/selesai", post(complete))
}
