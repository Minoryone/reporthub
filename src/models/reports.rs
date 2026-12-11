use sea_orm::entity::prelude::*;

pub use super::_entities::reports::{self, ActiveModel, Entity, Model};

#[async_trait::async_trait]
impl ActiveModelBehavior for ActiveModel {}
