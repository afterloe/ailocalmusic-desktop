use crate::ai::SecretStore;
use crate::db::Db;
use crate::player::PlayerService;
use crate::settings::SettingsStore;
use std::sync::Arc;

pub struct AppState {
    pub db: Arc<Db>,
    pub settings: Arc<SettingsStore>,
    pub player: Arc<PlayerService>,
    pub secrets: Arc<SecretStore>,
}
