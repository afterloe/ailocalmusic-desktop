use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiItem {
    pub song_id: i64,
    pub title: String,
    pub artist: String,
    pub reason: String,
    pub duration_ms: i64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiRecommendationResult {
    pub summary: String,
    pub provider: String,
    pub model: String,
    /// AI 顺带总结的听歌口味标签；旧版本持久化数据没有该字段时默认为空
    #[serde(default)]
    pub tags: Vec<String>,
    pub items: Vec<AiItem>,
    pub reasoning: String,
    pub from_local: bool,
    pub prompt_tokens: i64,
    pub completion_tokens: i64,
    pub total_tokens: i64,
    pub updated_at: i64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum AiEvent {
    Status {
        message: String,
    },
    Reasoning {
        delta: String,
        total: usize,
    },
    Content {
        delta: String,
        total: usize,
    },
    Usage {
        prompt: i64,
        completion: i64,
        total: i64,
    },
    Done {
        result: AiRecommendationResult,
    },
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiOptions {
    #[serde(default = "default_count")]
    pub count: u32,
    #[serde(default)]
    pub theme: String,
    #[serde(default)]
    pub exclude_playlist_ids: Vec<i64>,
}

fn default_count() -> u32 {
    30
}

impl AiOptions {
    pub fn normalized_count(&self) -> usize {
        self.count.clamp(1, 100) as usize
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiSettingsView {
    pub base_url: String,
    pub model: String,
    pub custom_prompt: String,
    pub has_key: bool,
    pub keyring_available: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiLibraryExport {
    pub library_text: String,
    pub prompt: String,
    pub count: usize,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiTasteTagsView {
    pub tags: Vec<String>,
    pub updated_at: i64,
}
