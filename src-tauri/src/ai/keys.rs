use crate::error::AppError;
use keyring::v1::Entry;
use std::sync::Mutex;

const SERVICE: &str = "cn.afterloe.ailocalmusic";
const ACCOUNT: &str = "deepseek";

pub struct SecretStore {
    cached: Mutex<Option<String>>,
    keyring_available: Mutex<bool>,
}

impl SecretStore {
    pub fn new() -> Self {
        let mut cached = None;
        let mut available = true;
        match Entry::new(SERVICE, ACCOUNT) {
            Ok(entry) => match entry.get_password() {
                Ok(password) => cached = Some(password),
                Err(_) => {
                    // No credential yet, or the system keyring is unavailable.
                }
            },
            Err(error) => {
                available = false;
                log::warn!("system keyring unavailable: {error}");
            }
        }
        Self {
            cached: Mutex::new(cached),
            keyring_available: Mutex::new(available),
        }
    }

    pub fn has_key(&self) -> bool {
        self.get().is_some()
    }

    pub fn keyring_available(&self) -> bool {
        self.keyring_available
            .lock()
            .map(|value| *value)
            .unwrap_or(false)
    }

    pub fn get(&self) -> Option<String> {
        if let Ok(cache) = self.cached.lock() {
            if let Some(key) = cache.as_ref() {
                return Some(key.clone());
            }
        }
        let Ok(entry) = Entry::new(SERVICE, ACCOUNT) else {
            return None;
        };
        let Ok(password) = entry.get_password() else {
            return None;
        };
        if let Ok(mut cache) = self.cached.lock() {
            *cache = Some(password.clone());
        }
        Some(password)
    }

    pub fn set(&self, key: &str) -> Result<(), AppError> {
        let key = key.trim();
        if key.is_empty() {
            return Err(AppError::new("ai_config", "API Key 不能为空"));
        }
        if let Ok(mut cache) = self.cached.lock() {
            *cache = Some(key.to_string());
        }
        match Entry::new(SERVICE, ACCOUNT) {
            Ok(entry) => match entry.set_password(key) {
                Ok(()) => {
                    if let Ok(mut available) = self.keyring_available.lock() {
                        *available = true;
                    }
                }
                Err(error) => {
                    log::warn!("failed to persist API key in system keyring: {error}");
                    if let Ok(mut available) = self.keyring_available.lock() {
                        *available = false;
                    }
                }
            },
            Err(error) => {
                log::warn!("system keyring unavailable: {error}");
                if let Ok(mut available) = self.keyring_available.lock() {
                    *available = false;
                }
            }
        }
        Ok(())
    }

    pub fn clear(&self) -> Result<(), AppError> {
        if let Ok(mut cache) = self.cached.lock() {
            *cache = None;
        }
        if let Ok(entry) = Entry::new(SERVICE, ACCOUNT) {
            let _ = entry.delete_credential();
        }
        Ok(())
    }
}
