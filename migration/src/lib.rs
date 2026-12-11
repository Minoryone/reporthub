#![allow(elided_lifetimes_in_paths)]
#![allow(clippy::wildcard_imports)]
pub use sea_orm_migration::prelude::*;
mod m20220101_000001_users;
mod m20261211_000001_add_username_to_users;
mod m20261211_000002_create_reports;
mod m20261211_000003_add_name_to_reports;

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(m20220101_000001_users::Migration),
            Box::new(m20261211_000001_add_username_to_users::Migration),
            Box::new(m20261211_000002_create_reports::Migration),
            Box::new(m20261211_000003_add_name_to_reports::Migration),
            // inject-above (do not remove this comment)
        ]
    }
}
