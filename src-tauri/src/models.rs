use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SongSort {
    Title,
    Artist,
    #[default]
    Added,
    Plays,
    Duration,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PlayMode {
    Sequence,
    #[default]
    Shuffle,
    Single,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SongDto {
    pub id: i64,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: i64,
    pub favorite: bool,
    pub play_count: i64,
}

#[derive(Clone, Debug)]
pub struct SongRecord {
    pub id: i64,
    pub uri: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: i64,
    pub favorite: bool,
    pub play_count: i64,
}

impl From<&SongRecord> for SongDto {
    fn from(record: &SongRecord) -> Self {
        Self {
            id: record.id,
            title: record.title.clone(),
            artist: record.artist.clone(),
            album: record.album.clone(),
            duration_ms: record.duration_ms,
            favorite: record.favorite,
            play_count: record.play_count,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistDto {
    pub id: i64,
    pub name: String,
    pub song_count: i64,
    pub created_at: i64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistDetailDto {
    pub playlist: PlaylistDto,
    pub songs: Vec<SongDto>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntryDto {
    pub song_id: i64,
    pub title: String,
    pub artist: String,
    pub played_at: i64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryOverviewDto {
    pub total_plays: i64,
    pub song_count: i64,
    pub top_artist: String,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MoveDirection {
    Up,
    Down,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricLineDto {
    pub time_ms: i64,
    pub text: String,
}
