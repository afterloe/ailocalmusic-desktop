mod migrations;

use crate::error::AppError;
use crate::models::{
    HistoryEntryDto, HistoryOverviewDto, MoveDirection, PlaylistDetailDto, PlaylistDto, SongDto,
    SongRecord, SongSort,
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Mutex;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryStats {
    pub song_count: i64,
    pub playlist_count: i64,
    pub play_count: i64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenUsageRow {
    pub day: String,
    pub prompt_tokens: i64,
    pub completion_tokens: i64,
    pub total_tokens: i64,
}

#[derive(Clone, Debug)]
pub struct LyricsRecord {
    pub content: String,
    pub offset_ms: i64,
}

pub struct Db {
    connection: Mutex<Connection>,
}

impl Db {
    pub fn open(path: &Path) -> Result<Self, AppError> {
        let connection = Connection::open(path)?;
        connection.execute_batch(
            "PRAGMA journal_mode = WAL;
       PRAGMA synchronous = NORMAL;
       PRAGMA foreign_keys = OFF;
       PRAGMA busy_timeout = 5000;",
        )?;
        migrations::apply(&connection)?;
        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    pub fn library_stats(&self) -> Result<LibraryStats, AppError> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| AppError::db("database lock poisoned"))?;
        let song_count =
            connection.query_row("SELECT COUNT(*) FROM songs", [], |row| row.get(0))?;
        let playlist_count =
            connection.query_row("SELECT COUNT(*) FROM playlists", [], |row| row.get(0))?;
        let play_count = connection.query_row(
            "SELECT COALESCE(SUM(play_count), 0) FROM songs",
            [],
            |row| row.get(0),
        )?;
        Ok(LibraryStats {
            song_count,
            playlist_count,
            play_count,
        })
    }

    pub fn query_songs(&self, query: &str, sort: SongSort) -> Result<Vec<SongDto>, AppError> {
        self.query_songs_filtered(query, sort, false)
    }

    pub fn query_favorites(&self, query: &str, sort: SongSort) -> Result<Vec<SongDto>, AppError> {
        self.query_songs_filtered(query, sort, true)
    }

    fn query_songs_filtered(
        &self,
        query: &str,
        sort: SongSort,
        favorites_only: bool,
    ) -> Result<Vec<SongDto>, AppError> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| AppError::db("database lock poisoned"))?;
        let order = match sort {
            SongSort::Title => "title COLLATE NOCASE ASC",
            SongSort::Artist => "artist COLLATE NOCASE ASC, title COLLATE NOCASE ASC",
            SongSort::Added => "added_at DESC, id DESC",
            SongSort::Plays => "play_count DESC, last_played_at DESC",
            SongSort::Duration => "duration DESC",
        };
        let favorite_condition = if favorites_only {
            "AND favorite = 1"
        } else {
            ""
        };
        let sql = format!(
            "SELECT id, title, artist, album, duration, play_count, favorite \
             FROM songs WHERE (?1 = '' OR title LIKE ?2 OR artist LIKE ?2 OR album LIKE ?2) \
             {favorite_condition} ORDER BY {order}"
        );
        let mut statement = connection.prepare(&sql)?;
        let rows = statement.query_map(
            params![query.trim(), format!("%{}%", query.trim())],
            |row| {
                Ok(SongDto {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    artist: row.get(2)?,
                    album: row.get(3)?,
                    duration_ms: row.get(4)?,
                    play_count: row.get(5)?,
                    favorite: row.get::<_, i64>(6)? != 0,
                })
            },
        )?;
        let mut songs = Vec::new();
        for row in rows {
            songs.push(row?);
        }
        Ok(songs)
    }

    pub fn get_song_record(&self, id: i64) -> Result<Option<SongRecord>, AppError> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| AppError::db("database lock poisoned"))?;
        let result = connection
            .query_row(
                "SELECT id, uri, title, artist, album, duration, favorite, play_count \
                 FROM songs WHERE id = ?1",
                params![id],
                |row| {
                    Ok(SongRecord {
                        id: row.get(0)?,
                        uri: row.get(1)?,
                        title: row.get(2)?,
                        artist: row.get(3)?,
                        album: row.get(4)?,
                        duration_ms: row.get(5)?,
                        favorite: row.get::<_, i64>(6)? != 0,
                        play_count: row.get(7)?,
                    })
                },
            )
            .optional()?;
        Ok(result)
    }

    pub fn songs_by_ids(&self, ids: &[i64]) -> Result<Vec<SongRecord>, AppError> {
        let mut records = Vec::with_capacity(ids.len());
        for id in ids {
            if let Some(record) = self.get_song_record(*id)? {
                records.push(record);
            }
        }
        Ok(records)
    }

    pub fn insert_scanned_song(
        &self,
        uri: &str,
        title: &str,
        artist: &str,
        album: &str,
        duration_ms: i64,
        file_name: &str,
        file_size: i64,
        mime_type: &str,
        added_at: i64,
    ) -> Result<bool, AppError> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| AppError::db("database lock poisoned"))?;
        let changed = connection.execute(
            "INSERT OR IGNORE INTO songs \
             (uri, title, artist, album, duration, file_name, file_size, mime_type, added_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                uri,
                title,
                artist,
                album,
                duration_ms,
                file_name,
                file_size,
                mime_type,
                added_at
            ],
        )?;
        Ok(changed > 0)
    }

    pub fn record_play(&self, song_id: i64) -> Result<(), AppError> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| AppError::db("database lock poisoned"))?;
        let now = now_ms();
        connection.execute(
            "UPDATE songs SET play_count = play_count + 1, last_played_at = ?2 WHERE id = ?1",
            params![song_id, now],
        )?;
        connection.execute(
            "INSERT INTO play_history (song_id, played_at) VALUES (?1, ?2)",
            params![song_id, now],
        )?;
        Ok(())
    }

    pub fn query_playlists(&self) -> Result<Vec<PlaylistDto>, AppError> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| AppError::db("database lock poisoned"))?;
        let mut statement = connection.prepare(
            "SELECT p.id, p.name, p.created_at, \
             (SELECT COUNT(*) FROM playlist_songs ps WHERE ps.playlist_id = p.id) \
             FROM playlists p ORDER BY p.created_at DESC, p.id DESC",
        )?;
        let rows = statement.query_map([], |row| {
            Ok(PlaylistDto {
                id: row.get(0)?,
                name: row.get(1)?,
                created_at: row.get(2)?,
                song_count: row.get(3)?,
            })
        })?;
        let mut playlists = Vec::new();
        for row in rows {
            playlists.push(row?);
        }
        Ok(playlists)
    }

    pub fn playlist_detail(&self, id: i64) -> Result<Option<PlaylistDetailDto>, AppError> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| AppError::db("database lock poisoned"))?;
        let playlist = connection
            .query_row(
                "SELECT p.id, p.name, p.created_at, \
                 (SELECT COUNT(*) FROM playlist_songs ps WHERE ps.playlist_id = p.id) \
                 FROM playlists p WHERE p.id = ?1",
                params![id],
                |row| {
                    Ok(PlaylistDto {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        created_at: row.get(2)?,
                        song_count: row.get(3)?,
                    })
                },
            )
            .optional()?;
        let Some(playlist) = playlist else {
            return Ok(None);
        };
        let mut statement = connection.prepare(
            "SELECT s.id, s.title, s.artist, s.album, s.duration, s.play_count, s.favorite \
             FROM songs s INNER JOIN playlist_songs ps ON ps.song_id = s.id \
             WHERE ps.playlist_id = ?1 ORDER BY ps.sort_order ASC",
        )?;
        let rows = statement.query_map(params![id], |row| {
            Ok(SongDto {
                id: row.get(0)?,
                title: row.get(1)?,
                artist: row.get(2)?,
                album: row.get(3)?,
                duration_ms: row.get(4)?,
                play_count: row.get(5)?,
                favorite: row.get::<_, i64>(6)? != 0,
            })
        })?;
        let mut songs = Vec::new();
        for row in rows {
            songs.push(row?);
        }
        Ok(Some(PlaylistDetailDto { playlist, songs }))
    }

    pub fn create_playlist(&self, name: &str) -> Result<i64, AppError> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| AppError::db("database lock poisoned"))?;
        connection.execute(
            "INSERT INTO playlists (name, cover_uri, created_at) VALUES (?1, '', ?2)",
            params![name, now_ms()],
        )?;
        Ok(connection.last_insert_rowid())
    }

    pub fn rename_playlist(&self, id: i64, name: &str) -> Result<(), AppError> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| AppError::db("database lock poisoned"))?;
        connection.execute(
            "UPDATE playlists SET name = ?2 WHERE id = ?1",
            params![id, name],
        )?;
        Ok(())
    }

    pub fn delete_playlist(&self, id: i64) -> Result<(), AppError> {
        let mut connection = self
            .connection
            .lock()
            .map_err(|_| AppError::db("database lock poisoned"))?;
        let transaction = connection.transaction()?;
        transaction.execute(
            "DELETE FROM playlist_songs WHERE playlist_id = ?1",
            params![id],
        )?;
        transaction.execute("DELETE FROM playlists WHERE id = ?1", params![id])?;
        transaction.commit()?;
        Ok(())
    }

    pub fn add_songs_to_playlist(
        &self,
        playlist_id: i64,
        song_ids: &[i64],
    ) -> Result<usize, AppError> {
        if song_ids.is_empty() {
            return Ok(0);
        }
        let mut connection = self
            .connection
            .lock()
            .map_err(|_| AppError::db("database lock poisoned"))?;
        let transaction = connection.transaction()?;
        let mut order: i64 = transaction.query_row(
            "SELECT COALESCE(MAX(sort_order), 0) FROM playlist_songs WHERE playlist_id = ?1",
            params![playlist_id],
            |row| row.get(0),
        )?;
        let mut existing: HashSet<i64> = HashSet::new();
        {
            let mut statement =
                transaction.prepare("SELECT song_id FROM playlist_songs WHERE playlist_id = ?1")?;
            let rows = statement.query_map(params![playlist_id], |row| row.get::<_, i64>(0))?;
            for row in rows {
                existing.insert(row?);
            }
        }
        let mut added = 0usize;
        for song_id in song_ids {
            if existing.contains(song_id) {
                continue;
            }
            order += 1;
            transaction.execute(
                "INSERT INTO playlist_songs (playlist_id, song_id, sort_order) VALUES (?1, ?2, ?3)",
                params![playlist_id, song_id, order],
            )?;
            existing.insert(*song_id);
            added += 1;
        }
        transaction.commit()?;
        Ok(added)
    }

    pub fn remove_songs_from_playlist(
        &self,
        playlist_id: i64,
        song_ids: &[i64],
    ) -> Result<(), AppError> {
        if song_ids.is_empty() {
            return Ok(());
        }
        let mut connection = self
            .connection
            .lock()
            .map_err(|_| AppError::db("database lock poisoned"))?;
        let transaction = connection.transaction()?;
        for song_id in song_ids {
            transaction.execute(
                "DELETE FROM playlist_songs WHERE playlist_id = ?1 AND song_id = ?2",
                params![playlist_id, song_id],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn move_playlist_song(
        &self,
        playlist_id: i64,
        song_id: i64,
        direction: MoveDirection,
    ) -> Result<(), AppError> {
        let mut connection = self
            .connection
            .lock()
            .map_err(|_| AppError::db("database lock poisoned"))?;
        let transaction = connection.transaction()?;
        let mut ids = Vec::new();
        let mut orders = Vec::new();
        {
            let mut statement = transaction.prepare(
                "SELECT song_id, sort_order FROM playlist_songs \
                 WHERE playlist_id = ?1 ORDER BY sort_order ASC",
            )?;
            let rows = statement.query_map(params![playlist_id], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?))
            })?;
            for row in rows {
                let (id, order) = row?;
                ids.push(id);
                orders.push(order);
            }
        }
        let Some(current_index) = ids.iter().position(|id| *id == song_id) else {
            return Ok(());
        };
        let target_index = match direction {
            MoveDirection::Up => current_index as isize - 1,
            MoveDirection::Down => current_index as isize + 1,
        };
        if target_index < 0 || target_index >= ids.len() as isize {
            return Ok(());
        }
        let target_index = target_index as usize;
        let current_order = orders[current_index];
        let target_order = orders[target_index];
        transaction.execute(
            "UPDATE playlist_songs SET sort_order = ?3 WHERE playlist_id = ?1 AND song_id = ?2",
            params![playlist_id, song_id, target_order],
        )?;
        transaction.execute(
            "UPDATE playlist_songs SET sort_order = ?3 WHERE playlist_id = ?1 AND song_id = ?2",
            params![playlist_id, ids[target_index], current_order],
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub fn set_favorite(&self, song_id: i64, favorite: bool) -> Result<(), AppError> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| AppError::db("database lock poisoned"))?;
        connection.execute(
            "UPDATE songs SET favorite = ?2 WHERE id = ?1",
            params![song_id, if favorite { 1 } else { 0 }],
        )?;
        Ok(())
    }

    pub fn history_entries(&self, limit: usize) -> Result<Vec<HistoryEntryDto>, AppError> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| AppError::db("database lock poisoned"))?;
        let limit = limit.clamp(1, 1000) as i64;
        let mut statement = connection.prepare(
            "SELECT h.song_id, s.title, s.artist, h.played_at \
             FROM play_history h INNER JOIN songs s ON s.id = h.song_id \
             ORDER BY h.played_at DESC LIMIT ?1",
        )?;
        let rows = statement.query_map(params![limit], |row| {
            Ok(HistoryEntryDto {
                song_id: row.get(0)?,
                title: row.get(1)?,
                artist: row.get(2)?,
                played_at: row.get(3)?,
            })
        })?;
        let mut entries = Vec::new();
        for row in rows {
            entries.push(row?);
        }
        Ok(entries)
    }

    pub fn history_overview(&self) -> Result<HistoryOverviewDto, AppError> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| AppError::db("database lock poisoned"))?;
        let total_plays =
            connection.query_row("SELECT COUNT(*) FROM play_history", [], |row| row.get(0))?;
        let song_count = connection.query_row(
            "SELECT COUNT(DISTINCT song_id) FROM play_history",
            [],
            |row| row.get(0),
        )?;
        let top_artist = connection
            .query_row(
                "SELECT s.artist FROM play_history h INNER JOIN songs s ON s.id = h.song_id \
                 WHERE s.artist <> '' GROUP BY s.artist ORDER BY COUNT(*) DESC LIMIT 1",
                [],
                |row| row.get::<_, String>(0),
            )
            .optional()?
            .unwrap_or_default();
        Ok(HistoryOverviewDto {
            total_plays,
            song_count,
            top_artist,
        })
    }

    /// 最近一条播放时间（毫秒），用于判断口味标签是否过期
    pub fn latest_played_at(&self) -> Result<i64, AppError> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| AppError::db("database lock poisoned"))?;
        let value = connection.query_row(
            "SELECT COALESCE(MAX(played_at), 0) FROM play_history",
            [],
            |row| row.get(0),
        )?;
        Ok(value)
    }

    pub fn purge_history(&self, days: i64) -> Result<usize, AppError> {
        let cutoff = now_ms() - days.max(1) * 86_400_000;
        let connection = self
            .connection
            .lock()
            .map_err(|_| AppError::db("database lock poisoned"))?;
        let deleted = connection.execute(
            "DELETE FROM play_history WHERE played_at < ?1",
            params![cutoff],
        )?;
        Ok(deleted)
    }

    pub fn recent_play_counts(&self, days: i64) -> Result<HashMap<i64, i64>, AppError> {
        let cutoff = now_ms() - days.max(1) * 86_400_000;
        let connection = self
            .connection
            .lock()
            .map_err(|_| AppError::db("database lock poisoned"))?;
        let mut statement = connection.prepare(
            "SELECT song_id, COUNT(*) FROM play_history WHERE played_at >= ?1 GROUP BY song_id",
        )?;
        let rows = statement.query_map(params![cutoff], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?))
        })?;
        let mut counts = HashMap::new();
        for row in rows {
            let (song_id, count) = row?;
            counts.insert(song_id, count);
        }
        Ok(counts)
    }

    pub fn top_artists(&self, limit: usize) -> Result<Vec<String>, AppError> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| AppError::db("database lock poisoned"))?;
        let limit = limit.clamp(1, 50) as i64;
        let mut statement = connection.prepare(
            "SELECT s.artist FROM play_history h INNER JOIN songs s ON s.id = h.song_id \
             WHERE s.artist <> '' GROUP BY s.artist ORDER BY COUNT(*) DESC LIMIT ?1",
        )?;
        let rows = statement.query_map(params![limit], |row| row.get::<_, String>(0))?;
        let mut artists = Vec::new();
        for row in rows {
            artists.push(row?);
        }
        Ok(artists)
    }

    pub fn playlist_song_ids(&self, playlist_id: i64) -> Result<Vec<i64>, AppError> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| AppError::db("database lock poisoned"))?;
        let mut statement =
            connection.prepare("SELECT song_id FROM playlist_songs WHERE playlist_id = ?1")?;
        let rows = statement.query_map(params![playlist_id], |row| row.get::<_, i64>(0))?;
        let mut ids = Vec::new();
        for row in rows {
            ids.push(row?);
        }
        Ok(ids)
    }

    /// 记录一次模型调用的 token 消耗；接口未返回 usage 时由调用方估算后传入
    pub fn add_token_usage(
        &self,
        model: &str,
        prompt_tokens: i64,
        completion_tokens: i64,
        total_tokens: i64,
    ) -> Result<(), AppError> {
        let prompt = prompt_tokens.max(0);
        let completion = completion_tokens.max(0);
        let total = if total_tokens > 0 {
            total_tokens
        } else {
            prompt + completion
        };
        if total <= 0 {
            return Ok(());
        }
        let connection = self
            .connection
            .lock()
            .map_err(|_| AppError::db("database lock poisoned"))?;
        connection.execute(
            "INSERT INTO token_usage \
             (model, prompt_tokens, completion_tokens, total_tokens, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![model, prompt, completion, total, now_ms()],
        )?;
        Ok(())
    }

    /// 按本地日期聚合 since_ms 以来的 token 消耗，顺手清理 30 天前的明细
    pub fn token_usage_since(&self, since_ms: i64) -> Result<Vec<TokenUsageRow>, AppError> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| AppError::db("database lock poisoned"))?;
        let _ = connection.execute(
            "DELETE FROM token_usage WHERE created_at < ?1",
            params![now_ms() - 30 * 86_400_000],
        );
        let mut statement = connection.prepare(
            "SELECT strftime('%Y-%m-%d', created_at / 1000, 'unixepoch', 'localtime') AS day, \
             SUM(prompt_tokens), SUM(completion_tokens), SUM(total_tokens) \
             FROM token_usage WHERE created_at >= ?1 GROUP BY day ORDER BY day",
        )?;
        let rows = statement.query_map(params![since_ms], |row| {
            Ok(TokenUsageRow {
                day: row.get(0)?,
                prompt_tokens: row.get(1)?,
                completion_tokens: row.get(2)?,
                total_tokens: row.get(3)?,
            })
        })?;
        let mut usage = Vec::new();
        for row in rows {
            usage.push(row?);
        }
        Ok(usage)
    }

    pub fn save_recommendation(
        &self,
        payload: &str,
        provider: &str,
        prompt_tokens: i64,
        completion_tokens: i64,
        total_tokens: i64,
    ) -> Result<(), AppError> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| AppError::db("database lock poisoned"))?;
        connection.execute(
            "INSERT INTO recommend_result \
             (id, payload, provider, prompt_tokens, completion_tokens, total_tokens, updated_at) \
             VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6) \
             ON CONFLICT(id) DO UPDATE SET payload = excluded.payload, \
             provider = excluded.provider, prompt_tokens = excluded.prompt_tokens, \
             completion_tokens = excluded.completion_tokens, \
             total_tokens = excluded.total_tokens, updated_at = excluded.updated_at",
            params![
                payload,
                provider,
                prompt_tokens,
                completion_tokens,
                total_tokens,
                now_ms()
            ],
        )?;
        Ok(())
    }

    pub fn load_recommendation_payload(&self) -> Result<Option<String>, AppError> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| AppError::db("database lock poisoned"))?;
        let payload = connection
            .query_row(
                "SELECT payload FROM recommend_result WHERE id = 1",
                [],
                |row| row.get::<_, String>(0),
            )
            .optional()?;
        Ok(payload)
    }

    pub fn song_id_by_uri(&self, uri: &str) -> Result<Option<i64>, AppError> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| AppError::db("database lock poisoned"))?;
        Ok(connection
            .query_row(
                "SELECT id FROM songs WHERE uri = ?1 LIMIT 1",
                params![uri],
                |row| row.get::<_, i64>(0),
            )
            .optional()?)
    }

    pub fn song_files(&self) -> Result<Vec<(i64, String, String)>, AppError> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| AppError::db("database lock poisoned"))?;
        let mut statement = connection.prepare("SELECT id, uri, title FROM songs")?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?;
        let mut files = Vec::new();
        for row in rows {
            files.push(row?);
        }
        Ok(files)
    }

    pub fn set_song_duration(&self, song_id: i64, duration_ms: u64) -> Result<(), AppError> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| AppError::db("database lock poisoned"))?;
        connection.execute(
            "UPDATE songs SET duration = ?2 WHERE id = ?1 AND duration <= 0",
            params![song_id, duration_ms as i64],
        )?;
        Ok(())
    }

    pub fn get_lyrics(&self, song_id: i64) -> Result<Option<LyricsRecord>, AppError> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| AppError::db("database lock poisoned"))?;
        let record = connection
            .query_row(
                "SELECT content, offset_ms FROM lyrics WHERE song_id = ?1",
                params![song_id],
                |row| {
                    Ok(LyricsRecord {
                        content: row.get(0)?,
                        offset_ms: row.get(1)?,
                    })
                },
            )
            .optional()?;
        Ok(record)
    }

    pub fn has_lyrics(&self, song_id: i64) -> Result<bool, AppError> {
        Ok(self
            .get_lyrics(song_id)?
            .map(|record| !record.content.trim().is_empty())
            .unwrap_or(false))
    }

    pub fn set_lyrics(&self, song_id: i64, content: &str, offset_ms: i64) -> Result<(), AppError> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| AppError::db("database lock poisoned"))?;
        connection.execute(
            "INSERT INTO lyrics (song_id, content, offset_ms, updated_at) VALUES (?1, ?2, ?3, ?4)              ON CONFLICT(song_id) DO UPDATE SET content = excluded.content,              offset_ms = excluded.offset_ms, updated_at = excluded.updated_at",
            params![song_id, content, offset_ms, now_ms()],
        )?;
        Ok(())
    }

    pub fn set_lyrics_offset(&self, song_id: i64, offset_ms: i64) -> Result<(), AppError> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| AppError::db("database lock poisoned"))?;
        connection.execute(
            "UPDATE lyrics SET offset_ms = ?2, updated_at = ?3 WHERE song_id = ?1",
            params![song_id, offset_ms, now_ms()],
        )?;
        Ok(())
    }

    pub fn delete_lyrics(&self, song_id: i64) -> Result<(), AppError> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| AppError::db("database lock poisoned"))?;
        connection.execute("DELETE FROM lyrics WHERE song_id = ?1", params![song_id])?;
        Ok(())
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self, AppError> {
        let connection = Connection::open_in_memory()?;
        connection.execute_batch(
            "PRAGMA foreign_keys = OFF;
       PRAGMA busy_timeout = 5000;",
        )?;
        migrations::apply(&connection)?;
        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    #[cfg(test)]
    pub fn connection(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.connection.lock().expect("database lock")
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_empty_schema() {
        let db = Db::open_in_memory().expect("in-memory database");
        let stats = db.library_stats().expect("stats");
        assert_eq!(stats.song_count, 0);
        assert_eq!(stats.playlist_count, 0);
        assert_eq!(stats.play_count, 0);
        let version: i64 = db
            .connection()
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .expect("user version");
        assert_eq!(version, 2);
    }

    #[test]
    fn records_and_aggregates_token_usage() {
        let db = Db::open_in_memory().expect("database");
        db.add_token_usage("deepseek-flash", 100, 50, 0)
            .expect("add");
        db.add_token_usage("deepseek-flash", 10, 5, 20)
            .expect("add");
        db.add_token_usage("deepseek-flash", 0, 0, 0).expect("skip");
        let rows = db.token_usage_since(0).expect("usage");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].prompt_tokens, 110);
        assert_eq!(rows[0].completion_tokens, 55);
        assert_eq!(rows[0].total_tokens, 170);
    }

    fn insert_song(db: &Db, uri: &str, title: &str, artist: &str) -> i64 {
        db.insert_scanned_song(uri, title, artist, "", 3000, "song.mp3", 1, "audio/mpeg", 1)
            .expect("insert");
        db.query_songs("", SongSort::Title)
            .expect("songs")
            .into_iter()
            .find(|song| song.title == title)
            .expect("song")
            .id
    }

    #[test]
    fn playlist_add_remove_and_history() {
        let db = Db::open_in_memory().expect("database");
        let first = insert_song(&db, "a.mp3", "A", "Artist");
        let second = insert_song(&db, "b.mp3", "B", "Artist");
        let playlist = db.create_playlist("测试歌单").expect("create");
        assert_eq!(
            db.add_songs_to_playlist(playlist, &[first, second, first])
                .expect("add"),
            2
        );
        let detail = db
            .playlist_detail(playlist)
            .expect("detail")
            .expect("exists");
        assert_eq!(detail.songs.len(), 2);
        assert_eq!(detail.playlist.song_count, 2);

        db.record_play(first).expect("play");
        db.record_play(first).expect("play again");
        assert_eq!(db.history_entries(10).expect("history").len(), 2);
        let overview = db.history_overview().expect("overview");
        assert_eq!(overview.total_plays, 2);
        assert_eq!(overview.song_count, 1);
        assert_eq!(overview.top_artist, "Artist");

        db.set_favorite(first, true).expect("favorite");
        let favorites = db.query_favorites("", SongSort::Title).expect("favorites");
        assert_eq!(favorites.len(), 1);
        assert_eq!(favorites[0].id, first);

        db.remove_songs_from_playlist(playlist, &[first])
            .expect("remove");
        assert_eq!(
            db.playlist_detail(playlist)
                .expect("detail")
                .expect("exists")
                .songs
                .len(),
            1
        );
    }
}
