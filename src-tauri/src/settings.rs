use crate::error::AppError;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SettingsData {
    #[serde(default)]
    pub scan_folders: Vec<String>,
    #[serde(default = "default_base_url")]
    pub ai_base_url: String,
    #[serde(default = "default_model")]
    pub ai_model: String,
    #[serde(default)]
    pub ai_custom_prompt: String,
    #[serde(default)]
    pub ai_taste_tags: Vec<String>,
    #[serde(default)]
    pub ai_taste_tags_sig: String,
    #[serde(default)]
    pub ai_taste_tags_at: i64,
    #[serde(default)]
    pub eq_enabled: bool,
    #[serde(default = "default_eq_bands")]
    pub eq_bands: Vec<f32>,
    #[serde(default)]
    pub close_to_tray: bool,
    #[serde(default)]
    pub auto_check_update: bool,
    #[serde(default)]
    pub update_endpoint: String,
}

impl Default for SettingsData {
    fn default() -> Self {
        Self {
            scan_folders: Vec::new(),
            ai_base_url: default_base_url(),
            ai_model: default_model(),
            ai_custom_prompt: String::new(),
            ai_taste_tags: Vec::new(),
            ai_taste_tags_sig: String::new(),
            ai_taste_tags_at: 0,
            eq_enabled: false,
            eq_bands: default_eq_bands(),
            close_to_tray: false,
            auto_check_update: false,
            update_endpoint: String::new(),
        }
    }
}

fn default_eq_bands() -> Vec<f32> {
    vec![0.0; 5]
}

#[derive(Clone, Debug)]
pub struct EqConfig {
    pub enabled: bool,
    pub bands: Vec<f32>,
}

#[derive(Clone, Debug)]
pub struct AppPreferences {
    pub close_to_tray: bool,
    pub auto_check_update: bool,
    pub update_endpoint: String,
}

fn default_base_url() -> String {
    "https://api.deepseek.com".to_string()
}

fn default_model() -> String {
    "deepseek-flash".to_string()
}

#[derive(Clone, Debug)]
pub struct AiConfig {
    pub base_url: String,
    pub model: String,
    pub custom_prompt: String,
}

pub struct SettingsStore {
    path: PathBuf,
    data: Mutex<SettingsData>,
}

impl SettingsStore {
    pub fn open(path: &Path) -> Result<Self, AppError> {
        let data = if path.exists() {
            let text = std::fs::read_to_string(path)?;
            serde_json::from_str::<SettingsData>(&text).unwrap_or_default()
        } else {
            SettingsData::default()
        };
        let store = Self {
            path: path.to_path_buf(),
            data: Mutex::new(data),
        };
        let data = store
            .data
            .lock()
            .map_err(|_| AppError::new("settings", "settings lock poisoned"))?;
        store.save_locked(&data)?;
        drop(data);
        Ok(store)
    }

    pub fn scan_folders(&self) -> Vec<String> {
        self.data
            .lock()
            .map(|data| data.scan_folders.clone())
            .unwrap_or_default()
    }

    pub fn add_scan_folder(&self, folder: String) -> Result<Vec<String>, AppError> {
        {
            let mut data = self
                .data
                .lock()
                .map_err(|_| AppError::new("settings", "settings lock poisoned"))?;
            if !data.scan_folders.iter().any(|item| item == &folder) {
                data.scan_folders.push(folder);
            }
            self.save_locked(&data)?;
        }
        Ok(self.scan_folders())
    }

    pub fn remove_scan_folder(&self, folder: &str) -> Result<Vec<String>, AppError> {
        {
            let mut data = self
                .data
                .lock()
                .map_err(|_| AppError::new("settings", "settings lock poisoned"))?;
            data.scan_folders.retain(|item| item != folder);
            self.save_locked(&data)?;
        }
        Ok(self.scan_folders())
    }

    pub fn ai_config(&self) -> AiConfig {
        self.data
            .lock()
            .map(|data| AiConfig {
                base_url: data.ai_base_url.clone(),
                model: data.ai_model.clone(),
                custom_prompt: data.ai_custom_prompt.clone(),
            })
            .unwrap_or_else(|_| AiConfig {
                base_url: default_base_url(),
                model: default_model(),
                custom_prompt: String::new(),
            })
    }

    pub fn eq_config(&self) -> EqConfig {
        self.data
            .lock()
            .map(|data| EqConfig {
                enabled: data.eq_enabled,
                bands: normalize_eq_bands(&data.eq_bands),
            })
            .unwrap_or_else(|_| EqConfig {
                enabled: false,
                bands: default_eq_bands(),
            })
    }

    pub fn app_preferences(&self) -> AppPreferences {
        self.data
            .lock()
            .map(|data| AppPreferences {
                close_to_tray: data.close_to_tray,
                auto_check_update: data.auto_check_update,
                update_endpoint: data.update_endpoint.clone(),
            })
            .unwrap_or_else(|_| AppPreferences {
                close_to_tray: false,
                auto_check_update: false,
                update_endpoint: String::new(),
            })
    }

    pub fn close_to_tray(&self) -> bool {
        self.app_preferences().close_to_tray
    }

    pub fn update_app_preferences(
        &self,
        close_to_tray: bool,
        auto_check_update: bool,
        update_endpoint: String,
    ) -> Result<AppPreferences, AppError> {
        let endpoint = update_endpoint.trim().to_string();
        if !endpoint.is_empty()
            && !(endpoint.starts_with("https://") || endpoint.starts_with("http://"))
        {
            return Err(AppError::new(
                "settings",
                "更新源地址必须是 http(s) URL，或留空",
            ));
        }
        {
            let mut data = self
                .data
                .lock()
                .map_err(|_| AppError::new("settings", "settings lock poisoned"))?;
            data.close_to_tray = close_to_tray;
            data.auto_check_update = auto_check_update && !endpoint.is_empty();
            data.update_endpoint = endpoint;
            self.save_locked(&data)?;
        }
        Ok(self.app_preferences())
    }

    pub fn update_eq_config(&self, enabled: bool, bands: Vec<f32>) -> Result<EqConfig, AppError> {
        {
            let mut data = self
                .data
                .lock()
                .map_err(|_| AppError::new("settings", "settings lock poisoned"))?;
            data.eq_enabled = enabled;
            data.eq_bands = normalize_eq_bands(&bands);
            self.save_locked(&data)?;
        }
        Ok(self.eq_config())
    }

    /// 已缓存的 AI 口味标签及历史签名/生成时间
    pub fn taste_tags_state(&self) -> (Vec<String>, String, i64) {
        self.data
            .lock()
            .map(|data| {
                (
                    data.ai_taste_tags.clone(),
                    data.ai_taste_tags_sig.clone(),
                    data.ai_taste_tags_at,
                )
            })
            .unwrap_or_default()
    }

    pub fn set_taste_tags(
        &self,
        tags: Vec<String>,
        signature: String,
        at: i64,
    ) -> Result<(), AppError> {
        {
            let mut data = self
                .data
                .lock()
                .map_err(|_| AppError::new("settings", "settings lock poisoned"))?;
            data.ai_taste_tags = tags;
            data.ai_taste_tags_sig = signature;
            data.ai_taste_tags_at = at;
            self.save_locked(&data)?;
        }
        Ok(())
    }

    pub fn touch_taste_tags_at(&self, at: i64) -> Result<(), AppError> {
        {
            let mut data = self
                .data
                .lock()
                .map_err(|_| AppError::new("settings", "settings lock poisoned"))?;
            data.ai_taste_tags_at = at;
            self.save_locked(&data)?;
        }
        Ok(())
    }

    pub fn update_ai_config(
        &self,
        base_url: String,
        model: String,
        custom_prompt: String,
    ) -> Result<AiConfig, AppError> {
        let base_url = base_url.trim().trim_end_matches('/').to_string();
        if !(base_url.starts_with("https://") || base_url.starts_with("http://")) {
            return Err(AppError::new("settings", "接口地址必须是 http(s) URL"));
        }
        let model = model.trim().to_string();
        if model.is_empty() {
            return Err(AppError::new("settings", "模型名不能为空"));
        }
        {
            let mut data = self
                .data
                .lock()
                .map_err(|_| AppError::new("settings", "settings lock poisoned"))?;
            data.ai_base_url = base_url;
            data.ai_model = model;
            data.ai_custom_prompt = custom_prompt.trim().to_string();
            self.save_locked(&data)?;
        }
        Ok(self.ai_config())
    }

    fn save_locked(&self, data: &SettingsData) -> Result<(), AppError> {
        let text = serde_json::to_string_pretty(data)
            .map_err(|error| AppError::new("settings", error.to_string()))?;
        std::fs::write(&self.path, text)?;
        Ok(())
    }
}

fn normalize_eq_bands(bands: &[f32]) -> Vec<f32> {
    let mut result = vec![0.0; 5];
    for index in 0..5 {
        if let Some(value) = bands.get(index) {
            result[index] = value.clamp(-12.0, 12.0);
        }
    }
    result
}
