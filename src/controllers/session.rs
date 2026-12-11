//! Login dan logout (pengganti AuthController).
use std::time::Duration;

use axum::{
    extract::{Form, State},
    response::Redirect,
};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use loco_rs::prelude::*;
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};
use serde::Deserialize;
use serde_json::json;

use super::common::*;
use crate::models::_entities::users as ent;

#[derive(Debug, Deserialize)]
struct LoginForm {
    username: String,
    password: String,
}

#[derive(Debug, Deserialize)]
struct CsrfForm {
    csrf: String,
}

async fn login_page(
    ViewEngine(v): ViewEngine<TeraView>,
    State(ctx): State<AppContext>,
    jar: CookieJar,
) -> Result<Response> {
    if current_user(&ctx, &jar).await.is_some() {
        return Ok(Redirect::to("/").into_response());
    }
    format::render().view(&v, "auth/login.html", json!({ "error": "", "old_username": "" }))
}

async fn login(
    ViewEngine(v): ViewEngine<TeraView>,
    State(ctx): State<AppContext>,
    jar: CookieJar,
    Form(form): Form<LoginForm>,
) -> Result<Response> {
    let key = format!("login:{}", form.username.to_lowercase());
    let fail = |msg: &str| {
        format::render().view(
            &v,
            "auth/login.html",
            json!({ "error": msg, "old_username": form.username }),
        )
    };

    // Maksimal 5 percobaan gagal per menit.
    if hit_count(&key, Duration::from_secs(60)) >= 5 {
        return fail("Terlalu banyak percobaan. Coba lagi dalam satu menit.");
    }

    let user = ent::Entity::find()
        .filter(ent::Column::Username.eq(form.username.clone()))
        .one(&ctx.db)
        .await?;

    let Some(user) = user.filter(|u| u.verify_password(&form.password)) else {
        record_hit(&key);
        return fail("Username atau kata sandi salah.");
    };

    clear_hits(&key);
    let jwt_cfg = ctx.config.get_jwt_config()?;
    let token = user.generate_jwt(&jwt_cfg.secret, jwt_cfg.expiration)?;
    let cookie = Cookie::build(("token", token))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .build();

    Ok((jar.add(cookie), Redirect::to("/")).into_response())
}

async fn logout(jar: CookieJar, Form(form): Form<CsrfForm>) -> Result<Response> {
    if !csrf_ok(&jar, &form.csrf) {
        return Ok(Redirect::to("/").into_response());
    }
    let jar = jar.remove(Cookie::build(("token", "")).path("/").build());
    Ok((jar, Redirect::to("/login")).into_response())
}

pub fn routes() -> Routes {
    Routes::new()
        .add("/login", get(login_page))
        .add("/login", post(login))
        .add("/logout", post(logout))
}
