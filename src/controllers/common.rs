//! Fungsi bersama: pengaturan, sesi (cookie JWT), CSRF, flash, dan pembatas laju.
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};

use axum::response::Redirect;
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use chrono::FixedOffset;
use loco_rs::{auth::jwt, prelude::*};
use serde::Deserialize;

use crate::models::users;

/// Zona waktu tampilan: WIB (UTC+7, tanpa DST).
pub fn wib() -> FixedOffset {
    FixedOffset::east_opt(7 * 3600).expect("offset valid")
}

// ---------- Pengaturan (bagian `settings:` di config/*.yaml) ----------

#[derive(Debug, Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub admin_email: String,
    #[serde(default)]
    pub mail_from: String,
    #[serde(default = "default_websites")]
    pub websites: Vec<String>,
}

fn default_websites() -> Vec<String> {
    vec!["SoPo Website".to_string()]
}

pub fn settings(ctx: &AppContext) -> Settings {
    ctx.config
        .settings
        .clone()
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_else(|| Settings {
            admin_email: String::new(),
            mail_from: String::new(),
            websites: default_websites(),
        })
}

// ---------- Sesi ----------

/// Pengguna yang sedang login (dari cookie `token`), atau None.
pub async fn current_user(ctx: &AppContext, jar: &CookieJar) -> Option<users::Model> {
    let token = jar.get("token")?.value().to_string();
    let secret = &ctx.config.get_jwt_config().ok()?.secret;
    let data = jwt::JWT::new(secret).validate(&token).ok()?;
    users::Model::find_by_pid(&ctx.db, &data.claims.pid).await.ok()
}

pub fn redirect_login() -> Response {
    Redirect::to("/login").into_response()
}

// ---------- CSRF (double-submit cookie) ----------

/// Ambil token CSRF dari cookie, atau buat baru.
pub fn csrf(jar: CookieJar) -> (CookieJar, String) {
    if let Some(c) = jar.get("csrf") {
        let v = c.value().to_string();
        return (jar, v);
    }
    let v = uuid::Uuid::new_v4().simple().to_string();
    let cookie = Cookie::build(("csrf", v.clone()))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .build();
    (jar.add(cookie), v)
}

pub fn csrf_ok(jar: &CookieJar, form_token: &str) -> bool {
    !form_token.is_empty() && jar.get("csrf").is_some_and(|c| c.value() == form_token)
}

// ---------- Flash message (kode pendek di cookie) ----------

pub fn set_flash(jar: CookieJar, code: &'static str) -> CookieJar {
    jar.add(Cookie::build(("flash", code)).path("/").same_site(SameSite::Lax).build())
}

/// Baca dan hapus flash. Mengembalikan (jar, success, warning).
pub fn take_flash(jar: CookieJar) -> (CookieJar, String, String) {
    let code = jar.get("flash").map(|c| c.value().to_string());
    let Some(code) = code else {
        return (jar, String::new(), String::new());
    };
    let jar = jar.remove(Cookie::build(("flash", "")).path("/").build());
    let (ok, warn) = match code.as_str() {
        "submitted" => ("Report berhasil dikirim ke admin.", ""),
        "email_failed" => (
            "",
            "Report tersimpan di Log Report, tetapi email gagal terkirim. Silakan hubungi admin.",
        ),
        "done" => ("Report ditandai selesai.", ""),
        "reopened" => ("Report dibuka kembali.", ""),
        _ => ("", ""),
    };
    (jar, ok.to_string(), warn.to_string())
}

// ---------- Pembatas laju sederhana (di memori) ----------

static HITS: LazyLock<Mutex<HashMap<String, Vec<Instant>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// Jumlah kejadian untuk `key` dalam `window` terakhir.
pub fn hit_count(key: &str, window: Duration) -> usize {
    let mut map = HITS.lock().expect("lock");
    let list = map.entry(key.to_string()).or_default();
    list.retain(|t| t.elapsed() < window);
    list.len()
}

pub fn record_hit(key: &str) {
    HITS.lock().expect("lock").entry(key.to_string()).or_default().push(Instant::now());
}

pub fn clear_hits(key: &str) {
    HITS.lock().expect("lock").remove(key);
}
