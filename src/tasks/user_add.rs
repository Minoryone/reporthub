//! Tambah pengguna yang boleh login, atau ganti kata sandinya (pengganti `php artisan user:add`).
//!
//!   cargo loco task user_add username:admin name:"Admin" email:admin@gmail.com password:rahasia123
use loco_rs::{prelude::*, task::Vars};
use sea_orm::{ActiveModelTrait, ColumnTrait, EntityTrait, IntoActiveModel, QueryFilter, Set};

use crate::models::{
    _entities::users as ent,
    users::{self, RegisterParams},
};

pub struct UserAdd;

#[async_trait]
impl Task for UserAdd {
    fn task(&self) -> TaskInfo {
        TaskInfo {
            name: "user_add".to_string(),
            detail: "Tambah pengguna atau ganti kata sandi: username name email password".to_string(),
        }
    }

    async fn run(&self, app_context: &AppContext, vars: &Vars) -> Result<()> {
        let username = vars.cli_arg("username")?.to_string();
        let name = vars.cli_arg("name")?.to_string();
        let email = vars.cli_arg("email")?.to_string();
        let password = vars.cli_arg("password")?.to_string();

        if password.chars().count() < 8 {
            return Err(Error::string("Kata sandi minimal 8 karakter."));
        }
        let db = &app_context.db;

        let existing = ent::Entity::find()
            .filter(ent::Column::Username.eq(username.clone()))
            .one(db)
            .await?;

        let user = match existing {
            Some(u) => u.into_active_model().reset_password(db, &password).await?,
            None => {
                users::Model::create_with_password(
                    db,
                    &RegisterParams { email, password, name },
                )
                .await?
            }
        };

        let mut am = user.into_active_model();
        am.username = Set(Some(username.clone()));
        am.update(db).await?;

        println!("Pengguna '{username}' siap digunakan.");
        Ok(())
    }
}
