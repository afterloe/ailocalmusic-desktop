use crate::db::Db;
use crate::error::AppError;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::tag::Accessor;
use serde::Serialize;
use std::path::Path;
use std::time::UNIX_EPOCH;
use walkdir::WalkDir;

const AUDIO_EXTENSIONS: [&str; 8] = ["mp3", "flac", "m4a", "aac", "ogg", "wav", "opus", "wma"];

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanSummary {
    pub scanned: usize,
    pub imported: usize,
    pub skipped: usize,
    pub failed: usize,
    pub folders: usize,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum ScanEvent {
    Started {
        total: usize,
    },
    Progress {
        current: usize,
        total: usize,
        file: String,
    },
    Finished {
        summary: ScanSummary,
    },
}

pub fn scan<F>(db: &Db, folders: &[String], mut emit: F) -> Result<ScanSummary, AppError>
where
    F: FnMut(ScanEvent),
{
    let mut files: Vec<std::path::PathBuf> = Vec::new();
    for folder in folders {
        let root = Path::new(folder);
        if !root.exists() {
            continue;
        }
        for entry in WalkDir::new(root).follow_links(false).into_iter().flatten() {
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.path();
            if is_audio(path) {
                files.push(path.to_path_buf());
            }
        }
    }

    let total = files.len();
    emit(ScanEvent::Started { total });
    let mut summary = ScanSummary {
        scanned: total,
        imported: 0,
        skipped: 0,
        failed: 0,
        folders: folders.len(),
    };

    for (index, path) in files.iter().enumerate() {
        let result = import_file(db, path);
        match result {
            Ok(true) => summary.imported += 1,
            Ok(false) => summary.skipped += 1,
            Err(error) => {
                summary.failed += 1;
                log::warn!("scan failed for {}: {}", path.display(), error);
            }
        }
        emit(ScanEvent::Progress {
            current: index + 1,
            total,
            file: path
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_default(),
        });
    }

    emit(ScanEvent::Finished {
        summary: summary.clone(),
    });
    Ok(summary)
}

fn import_file(db: &Db, path: &Path) -> Result<bool, AppError> {
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();
    let extension = path
        .extension()
        .map(|value| value.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let metadata = std::fs::metadata(path)?;
    let added_at = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or_else(|| {
            std::time::SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|duration| duration.as_millis() as i64)
                .unwrap_or(0)
        });
    let tags = read_tags(path);
    let title = tags
        .as_ref()
        .and_then(|value| value.title.clone())
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| {
            path.file_stem()
                .map(|value| value.to_string_lossy().to_string())
                .unwrap_or_else(|| "未知歌曲".to_string())
        });
    let artist = tags
        .as_ref()
        .and_then(|value| value.artist.clone())
        .unwrap_or_default();
    let album = tags
        .as_ref()
        .and_then(|value| value.album.clone())
        .unwrap_or_default();
    let duration = tags.as_ref().map(|value| value.duration_ms).unwrap_or(0);
    let uri = path.to_string_lossy().to_string();
    let inserted = db.insert_scanned_song(
        &uri,
        &title,
        &artist,
        &album,
        duration,
        &file_name,
        metadata.len() as i64,
        mime_for(&extension),
        added_at,
    )?;
    if let Some(song_id) = db.song_id_by_uri(&uri)? {
        import_sidecar_lyrics(db, song_id, path);
    }
    Ok(inserted)
}

fn import_sidecar_lyrics(db: &Db, song_id: i64, audio_path: &Path) {
    if db.has_lyrics(song_id).unwrap_or(false) {
        return;
    }
    let Some(lrc_path) = crate::lyrics::sidecar_lrc(audio_path) else {
        return;
    };
    let Ok(bytes) = std::fs::read(&lrc_path) else {
        return;
    };
    let text = crate::text::decode_text(&bytes);
    if text.trim().is_empty() {
        return;
    }
    if let Err(error) = db.set_lyrics(song_id, &text, 0) {
        log::warn!(
            "failed to attach lyrics for {}: {error}",
            audio_path.display()
        );
    }
}

struct Tags {
    title: Option<String>,
    artist: Option<String>,
    album: Option<String>,
    duration_ms: i64,
}

fn read_tags(path: &Path) -> Option<Tags> {
    let parsed = lofty::read_from_path(path).ok()?;
    let duration_ms = parsed.properties().duration().as_millis() as i64;
    let tag = parsed.primary_tag().or_else(|| parsed.first_tag());
    let (title, artist, album) = if let Some(tag) = tag {
        (
            tag.title().map(|value| value.into_owned()),
            tag.artist().map(|value| value.into_owned()),
            tag.album().map(|value| value.into_owned()),
        )
    } else {
        (None, None, None)
    };
    Some(Tags {
        title,
        artist,
        album,
        duration_ms,
    })
}

fn is_audio(path: &Path) -> bool {
    path.extension()
        .map(|extension| {
            AUDIO_EXTENSIONS.contains(&extension.to_string_lossy().to_lowercase().as_str())
        })
        .unwrap_or(false)
}

fn mime_for(extension: &str) -> &'static str {
    match extension {
        "mp3" => "audio/mpeg",
        "flac" => "audio/flac",
        "m4a" => "audio/mp4",
        "aac" => "audio/aac",
        "ogg" => "audio/ogg",
        "wav" => "audio/wav",
        "opus" => "audio/opus",
        "wma" => "audio/x-ms-wma",
        _ => "application/octet-stream",
    }
}
