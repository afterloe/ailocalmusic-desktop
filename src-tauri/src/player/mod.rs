mod queue;

use crate::db::Db;
use crate::error::AppError;
use crate::models::{PlayMode, SongDto, SongRecord};
use crate::playback::decoder::open_audio;
use crate::playback::eq::{EqSettingsDto, EqShared, EqSource};
use queue::QueueState;
use rodio::source::SeekError;
use rodio::{ChannelCount, DeviceSinkBuilder, MixerDeviceSink, Player, SampleRate, Source};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerSnapshot {
    pub current_song: Option<SongDto>,
    pub queue: Vec<SongDto>,
    pub current_index: Option<usize>,
    pub is_playing: bool,
    pub mode: PlayMode,
    pub volume: f32,
    pub source: String,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub audio_error: Option<String>,
}

impl PlayerSnapshot {
    fn empty() -> Self {
        Self {
            current_song: None,
            queue: Vec::new(),
            current_index: None,
            is_playing: false,
            mode: PlayMode::Shuffle,
            volume: 0.8,
            source: String::new(),
            position_ms: 0,
            duration_ms: 0,
            audio_error: None,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProgressPayload {
    position_ms: u64,
    duration_ms: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct HistoryPayload {
    song_id: i64,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct PersistedPlayer {
    queue: Vec<i64>,
    current_song_id: Option<i64>,
    position_ms: u64,
    mode: PlayMode,
    volume: f32,
    source: String,
}

#[derive(Debug)]
enum PlayerCommand {
    PlayQueue {
        song_ids: Vec<i64>,
        start_index: usize,
        source: String,
        mode: PlayMode,
        autoplay: bool,
    },
    PlayLibrary {
        song_id: i64,
        visible_song_ids: Vec<i64>,
        source: String,
    },
    PlayIndex {
        index: usize,
        autoplay: bool,
    },
    Toggle,
    Play,
    Pause,
    Next,
    Previous,
    Seek(u64),
    SetVolume(f32),
    SetMode(PlayMode),
    RemoveQueueItem(usize),
    ClearQueue,
}

pub struct PlayerService {
    sender: Sender<PlayerCommand>,
    snapshot: Arc<Mutex<PlayerSnapshot>>,
    eq: Arc<EqShared>,
}

impl PlayerService {
    pub fn new(
        db: Arc<Db>,
        app: AppHandle,
        data_dir: PathBuf,
        eq_enabled: bool,
        eq_bands: Vec<f32>,
    ) -> Self {
        let (sender, receiver) = mpsc::channel();
        let snapshot = Arc::new(Mutex::new(PlayerSnapshot::empty()));
        let shared = snapshot.clone();
        let eq = Arc::new(EqShared::new(eq_enabled, &eq_bands));
        let runtime_eq = eq.clone();
        std::thread::Builder::new()
            .name("ailocalmusic-player".to_string())
            .spawn(move || {
                crate::playback::init_platform_audio();
                let mut runtime = PlayerRuntime::new(db, app, shared, data_dir, runtime_eq);
                runtime.run(receiver);
            })
            .expect("failed to spawn the player thread");
        Self {
            sender,
            snapshot,
            eq,
        }
    }

    pub fn eq_settings(&self) -> EqSettingsDto {
        self.eq.snapshot()
    }

    pub fn set_eq(&self, enabled: bool, bands: &[f32]) {
        self.eq.set(enabled, bands);
    }

    pub fn snapshot(&self) -> PlayerSnapshot {
        self.snapshot
            .lock()
            .map(|snapshot| snapshot.clone())
            .unwrap_or_else(|_| PlayerSnapshot::empty())
    }

    fn send(&self, command: PlayerCommand) -> Result<(), AppError> {
        self.sender
            .send(command)
            .map_err(|_| AppError::new("player", "播放器线程已停止"))
    }

    pub fn play_queue(
        &self,
        song_ids: Vec<i64>,
        start_index: usize,
        source: String,
        mode: PlayMode,
        autoplay: bool,
    ) -> Result<(), AppError> {
        self.send(PlayerCommand::PlayQueue {
            song_ids,
            start_index,
            source,
            mode,
            autoplay,
        })
    }

    pub fn play_library_song(
        &self,
        song_id: i64,
        visible_song_ids: Vec<i64>,
        source: String,
    ) -> Result<(), AppError> {
        self.send(PlayerCommand::PlayLibrary {
            song_id,
            visible_song_ids,
            source,
        })
    }

    pub fn play_index(&self, index: usize, autoplay: bool) -> Result<(), AppError> {
        self.send(PlayerCommand::PlayIndex { index, autoplay })
    }

    pub fn toggle(&self) -> Result<(), AppError> {
        self.send(PlayerCommand::Toggle)
    }

    pub fn play(&self) -> Result<(), AppError> {
        self.send(PlayerCommand::Play)
    }

    pub fn pause(&self) -> Result<(), AppError> {
        self.send(PlayerCommand::Pause)
    }

    pub fn next(&self) -> Result<(), AppError> {
        self.send(PlayerCommand::Next)
    }

    pub fn previous(&self) -> Result<(), AppError> {
        self.send(PlayerCommand::Previous)
    }

    pub fn seek(&self, position_ms: u64) -> Result<(), AppError> {
        self.send(PlayerCommand::Seek(position_ms))
    }

    pub fn set_volume(&self, volume: f32) -> Result<(), AppError> {
        self.send(PlayerCommand::SetVolume(volume))
    }

    pub fn set_mode(&self, mode: PlayMode) -> Result<(), AppError> {
        self.send(PlayerCommand::SetMode(mode))
    }

    pub fn remove_queue_item(&self, index: usize) -> Result<(), AppError> {
        self.send(PlayerCommand::RemoveQueueItem(index))
    }

    pub fn clear_queue(&self) -> Result<(), AppError> {
        self.send(PlayerCommand::ClearQueue)
    }
}

/// Shared state written by the audio thread and polled by the player thread.
///
/// `generation` changes the first time a queued source produces a sample. That
/// is how the player notices a gapless transition: the next track is decoded
/// and appended while the current one is still playing, so there is no command
/// or callback at the exact boundary.
struct TrackSignal {
    generation: AtomicU64,
    active_id: AtomicI64,
}

impl TrackSignal {
    fn new() -> Self {
        Self {
            generation: AtomicU64::new(0),
            active_id: AtomicI64::new(-1),
        }
    }
}

struct TrackTap<S> {
    inner: S,
    id: i64,
    signal: Arc<TrackSignal>,
    started: bool,
}

impl<S> TrackTap<S> {
    fn new(inner: S, id: i64, signal: Arc<TrackSignal>) -> Self {
        Self {
            inner,
            id,
            signal,
            started: false,
        }
    }
}

impl<S> Iterator for TrackTap<S>
where
    S: Source<Item = f32>,
{
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if !self.started {
            self.started = true;
            self.signal.active_id.store(self.id, Ordering::Release);
            self.signal.generation.fetch_add(1, Ordering::Release);
        }
        self.inner.next()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

impl<S> Source for TrackTap<S>
where
    S: Source<Item = f32>,
{
    fn current_span_len(&self) -> Option<usize> {
        self.inner.current_span_len()
    }

    fn channels(&self) -> ChannelCount {
        self.inner.channels()
    }

    fn sample_rate(&self) -> SampleRate {
        self.inner.sample_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }

    fn try_seek(&mut self, position: Duration) -> Result<(), SeekError> {
        self.inner.try_seek(position)
    }
}

struct AudioOutput {
    sink: MixerDeviceSink,
    player: Player,
    eq: Arc<EqShared>,
}

impl AudioOutput {
    fn open(eq: Arc<EqShared>) -> Result<Self, String> {
        let mut sink = DeviceSinkBuilder::open_default_sink().map_err(|error| error.to_string())?;
        sink.log_on_drop(false);
        let player = Player::connect_new(sink.mixer());
        Ok(Self { sink, player, eq })
    }

    /// Replace the whole audio queue with a single track.
    fn start(
        &mut self,
        path: &Path,
        song_id: i64,
        position: Duration,
        volume: f32,
    ) -> Result<(Arc<TrackSignal>, Option<Duration>), String> {
        let decoded = open_audio(path)?;
        let duration = decoded.duration;
        let signal = Arc::new(TrackSignal::new());
        let source = EqSource::new(decoded.source, self.eq.clone());
        let tap = TrackTap::new(source, song_id, signal.clone());
        self.player = Player::connect_new(self.sink.mixer());
        self.player.set_volume(volume);
        self.player.append(tap);
        self.player.play();
        if position > Duration::ZERO {
            self.player
                .try_seek(position)
                .map_err(|error| format!("{error:?}"))?;
        }
        Ok((signal, duration))
    }

    /// Append the next track to the currently playing queue. This is the
    /// gapless part: rodio switches sources inside the same output stream, so
    /// there is no device re-open or silence between tracks.
    fn enqueue(
        &mut self,
        path: &Path,
        song_id: i64,
        signal: &Arc<TrackSignal>,
    ) -> Result<Option<Duration>, String> {
        let decoded = open_audio(path)?;
        let duration = decoded.duration;
        let source = EqSource::new(decoded.source, self.eq.clone());
        let tap = TrackTap::new(source, song_id, signal.clone());
        self.player.append(tap);
        Ok(duration)
    }
}

struct Preloaded {
    index: usize,
    song_id: i64,
    duration: Option<Duration>,
}

const PRELOAD_AHEAD: Duration = Duration::from_secs(6);

struct PlayerRuntime {
    db: Arc<Db>,
    app: AppHandle,
    shared: Arc<Mutex<PlayerSnapshot>>,
    queue: QueueState,
    audio: Option<AudioOutput>,
    signal: Option<Arc<TrackSignal>>,
    awaiting_initial: bool,
    last_generation: u64,
    preloaded: Option<Preloaded>,
    preload_failed_for: Option<i64>,
    current: Option<SongRecord>,
    is_playing: bool,
    volume: f32,
    position_ms: u64,
    duration_ms: u64,
    audio_error: Option<String>,
    last_progress_at: Instant,
    last_media_at: Instant,
    data_dir: PathBuf,
    eq: Arc<EqShared>,
}

impl PlayerRuntime {
    fn new(
        db: Arc<Db>,
        app: AppHandle,
        shared: Arc<Mutex<PlayerSnapshot>>,
        data_dir: PathBuf,
        eq: Arc<EqShared>,
    ) -> Self {
        let mut runtime = Self {
            db,
            app,
            shared,
            queue: QueueState::new(),
            audio: None,
            signal: None,
            awaiting_initial: false,
            last_generation: 0,
            preloaded: None,
            preload_failed_for: None,
            current: None,
            is_playing: false,
            volume: 0.8,
            position_ms: 0,
            duration_ms: 0,
            audio_error: None,
            last_progress_at: Instant::now(),
            last_media_at: Instant::now(),
            data_dir,
            eq,
        };
        runtime.restore();
        runtime
    }

    fn restore(&mut self) {
        let path = self.data_dir.join("player_state.json");
        let Ok(text) = std::fs::read_to_string(&path) else {
            return;
        };
        let Ok(saved) = serde_json::from_str::<PersistedPlayer>(&text) else {
            return;
        };
        if saved.queue.is_empty() {
            return;
        }
        let Ok(records) = self.db.songs_by_ids(&saved.queue) else {
            return;
        };
        if records.is_empty() {
            return;
        }
        let start_index = saved
            .current_song_id
            .and_then(|id| records.iter().position(|record| record.id == id))
            .unwrap_or(0);
        self.queue
            .replace(records, start_index, saved.mode, saved.source);
        self.volume = saved.volume.clamp(0.0, 1.0);
        self.position_ms = saved.position_ms;
        self.current = self.queue.current_record().cloned();
        self.duration_ms = self
            .current
            .as_ref()
            .map(|record| record.duration_ms.max(0) as u64)
            .unwrap_or(0);
        self.position_ms = self.position_ms.min(self.duration_ms);
        self.is_playing = false;
        self.publish_state();
    }

    fn persist(&self) {
        let saved = PersistedPlayer {
            queue: self.queue.records.iter().map(|record| record.id).collect(),
            current_song_id: self.queue.current_record().map(|record| record.id),
            position_ms: self.position_ms,
            mode: self.queue.mode,
            volume: self.volume,
            source: self.queue.source.clone(),
        };
        let Ok(text) = serde_json::to_string_pretty(&saved) else {
            return;
        };
        if let Err(error) = std::fs::write(self.data_dir.join("player_state.json"), text) {
            log::warn!("failed to save player state: {error}");
        }
    }

    fn run(&mut self, receiver: Receiver<PlayerCommand>) {
        loop {
            match receiver.recv_timeout(Duration::from_millis(200)) {
                Ok(command) => {
                    if let Err(error) = self.dispatch(command) {
                        log::warn!("player command failed: {error}");
                        self.audio_error = Some(error.message.clone());
                        self.publish_state();
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => self.tick(),
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
    }

    fn dispatch(&mut self, command: PlayerCommand) -> Result<(), AppError> {
        match command {
            PlayerCommand::PlayQueue {
                song_ids,
                start_index,
                source,
                mode,
                autoplay,
            } => {
                let records = self.db.songs_by_ids(&song_ids)?;
                if records.is_empty() {
                    return Err(AppError::new("queue", "播放队列为空"));
                }
                self.queue.replace(records, start_index, mode, source);
                self.play_current(autoplay, 0, true)?;
            }
            PlayerCommand::PlayLibrary {
                song_id,
                visible_song_ids,
                source,
            } => {
                let mut records = self.db.songs_by_ids(&visible_song_ids)?;
                if !records.iter().any(|record| record.id == song_id) {
                    if let Some(record) = self.db.get_song_record(song_id)? {
                        records.push(record);
                    }
                }
                if records.is_empty() {
                    return Err(AppError::new("queue", "歌曲不存在"));
                }
                self.queue.append(records, song_id, source);
                self.play_current(true, 0, true)?;
            }
            PlayerCommand::PlayIndex { index, autoplay } => {
                if index >= self.queue.records.len() {
                    return Ok(());
                }
                self.queue.current = Some(index);
                self.play_current(autoplay, 0, true)?;
            }
            PlayerCommand::Toggle => {
                if self.current.is_none() {
                    return Ok(());
                }
                if self.is_playing {
                    if let Some(audio) = &self.audio {
                        audio.player.pause();
                    }
                    self.is_playing = false;
                } else {
                    if self.audio.is_none() {
                        self.play_current(true, self.position_ms, true)?;
                        return Ok(());
                    }
                    if let Some(audio) = &self.audio {
                        audio.player.play();
                    }
                    self.is_playing = true;
                }
                self.publish_state();
            }
            PlayerCommand::Play => {
                if self.current.is_none() {
                    return Ok(());
                }
                if self.audio.is_none() {
                    self.play_current(true, self.position_ms, true)?;
                    return Ok(());
                }
                if let Some(audio) = &self.audio {
                    audio.player.play();
                }
                self.is_playing = true;
                self.publish_state();
            }
            PlayerCommand::Pause => {
                if let Some(audio) = &self.audio {
                    audio.player.pause();
                }
                self.is_playing = false;
                self.publish_state();
            }
            PlayerCommand::Next => {
                if let Some(_) = self.queue.next_manual() {
                    self.play_current(true, 0, true)?;
                }
            }
            PlayerCommand::Previous => {
                if let Some(_) = self.queue.previous_manual() {
                    self.play_current(true, 0, true)?;
                }
            }
            PlayerCommand::Seek(position_ms) => {
                let target = if self.duration_ms > 0 {
                    position_ms.min(self.duration_ms)
                } else {
                    position_ms
                };
                if let Some(audio) = &self.audio {
                    audio
                        .player
                        .try_seek(Duration::from_millis(target))
                        .map_err(|error| AppError::new("audio", format!("{error:?}")))?;
                    self.position_ms = target;
                    self.publish_progress();
                }
            }
            PlayerCommand::SetVolume(volume) => {
                self.volume = volume.clamp(0.0, 1.0);
                if let Some(audio) = &self.audio {
                    audio.player.set_volume(self.volume);
                }
                self.publish_state();
            }
            PlayerCommand::SetMode(mode) => {
                if self.queue.mode == mode {
                    return Ok(());
                }
                let had_preload = self.preloaded.is_some();
                self.queue.set_mode(mode);
                if had_preload {
                    // The queued source was chosen for the old mode. Rebuild
                    // the output queue at the current position so the next
                    // gapless transition follows the new order.
                    self.reload_current()?;
                } else {
                    self.publish_state();
                }
            }
            PlayerCommand::RemoveQueueItem(index) => {
                let was_current = self.queue.current == Some(index);
                let was_playing = self.is_playing;
                let had_preload = self.preloaded.is_some();
                if !self.queue.remove(index) {
                    return Ok(());
                }
                if self.queue.records.is_empty() {
                    self.audio = None;
                    self.signal = None;
                    self.preloaded = None;
                    self.current = None;
                    self.is_playing = false;
                    self.position_ms = 0;
                    self.duration_ms = 0;
                    self.publish_state();
                } else if was_current {
                    self.play_current(was_playing, 0, true)?;
                } else if had_preload {
                    self.reload_current()?;
                } else {
                    self.publish_state();
                }
            }
            PlayerCommand::ClearQueue => {
                self.queue.clear();
                self.audio = None;
                self.signal = None;
                self.preloaded = None;
                self.current = None;
                self.is_playing = false;
                self.position_ms = 0;
                self.duration_ms = 0;
                self.audio_error = None;
                self.publish_state();
            }
        }
        Ok(())
    }

    fn play_current(
        &mut self,
        autoplay: bool,
        position_ms: u64,
        record_history: bool,
    ) -> Result<(), AppError> {
        let Some(record) = self.queue.current_record().cloned() else {
            self.current = None;
            self.is_playing = false;
            self.publish_state();
            return Ok(());
        };
        self.current = Some(record.clone());
        self.preloaded = None;
        self.preload_failed_for = None;
        self.duration_ms = record.duration_ms.max(0) as u64;
        self.position_ms = position_ms.min(self.duration_ms);
        if self.audio.is_none() {
            match AudioOutput::open(self.eq.clone()) {
                Ok(audio) => self.audio = Some(audio),
                Err(error) => {
                    self.audio_error = Some(format!("音频设备不可用：{error}"));
                    self.is_playing = false;
                    self.publish_state();
                    return Err(AppError::new("audio", format!("音频设备不可用：{error}")));
                }
            }
        }
        let result = self.audio.as_mut().map(|audio| {
            audio.start(
                Path::new(&record.uri),
                record.id,
                Duration::from_millis(self.position_ms),
                self.volume,
            )
        });
        match result {
            Some(Ok((signal, decoded_duration))) => {
                self.signal = Some(signal);
                self.awaiting_initial = true;
                self.last_generation = 0;
                self.audio_error = None;
                self.is_playing = autoplay;
                if record.duration_ms <= 0 {
                    if let Some(duration) = decoded_duration.filter(|value| !value.is_zero()) {
                        self.duration_ms = duration.as_millis() as u64;
                        if let Err(error) = self.db.set_song_duration(record.id, self.duration_ms) {
                            log::warn!("failed to persist decoded duration: {error}");
                        }
                    }
                }
                if !autoplay {
                    if let Some(audio) = &self.audio {
                        audio.player.pause();
                    }
                }
                self.publish_state();
                if autoplay && record_history {
                    self.record_play(record.id);
                }
            }
            Some(Err(error)) => {
                self.audio_error = Some(format!("无法播放：{error}"));
                self.is_playing = false;
                self.publish_state();
                return Err(AppError::new("audio", format!("无法播放：{error}")));
            }
            None => {
                self.is_playing = false;
                self.publish_state();
                return Err(AppError::new("audio", "音频设备不可用"));
            }
        }
        self.last_progress_at = Instant::now();
        Ok(())
    }

    /// Recreate the output queue for the current song without counting another
    /// play. Used when queue edits invalidate a preloaded next track.
    fn reload_current(&mut self) -> Result<(), AppError> {
        let autoplay = self.is_playing;
        let position = self.position_ms;
        self.play_current(autoplay, position, false)
    }

    fn tick(&mut self) {
        if !self.is_playing {
            return;
        }
        {
            let Some(audio) = &self.audio else {
                return;
            };
            if audio.player.is_paused() {
                return;
            }
        }

        let generation = self
            .signal
            .as_ref()
            .map(|signal| signal.generation.load(Ordering::Acquire))
            .unwrap_or(0);
        let mut switched = false;
        if generation != self.last_generation {
            self.last_generation = generation;
            if self.awaiting_initial {
                self.awaiting_initial = false;
            } else if let Some(preloaded) = self.preloaded.take() {
                let active = self
                    .signal
                    .as_ref()
                    .map(|signal| signal.active_id.load(Ordering::Acquire))
                    .unwrap_or(-1);
                if active == preloaded.song_id {
                    self.queue.commit_index(preloaded.index);
                    if let Some(record) = self.queue.current_record().cloned() {
                        self.current = Some(record.clone());
                        self.duration_ms = if record.duration_ms > 0 {
                            record.duration_ms as u64
                        } else {
                            preloaded
                                .duration
                                .map(|value| value.as_millis() as u64)
                                .unwrap_or(0)
                        };
                        self.position_ms = 0;
                        self.audio_error = None;
                        self.record_play(record.id);
                        self.publish_state();
                        switched = true;
                    }
                } else {
                    log::warn!(
                        "gapless preload mismatch: expected {}, audio started {}",
                        preloaded.song_id,
                        active
                    );
                }
            }
        }

        let (position, empty) = {
            let Some(audio) = &self.audio else {
                return;
            };
            (
                audio.player.get_pos().as_millis() as u64,
                audio.player.empty(),
            )
        };

        if !switched {
            self.position_ms = position;
        }

        if self.last_progress_at.elapsed() >= Duration::from_millis(250) {
            self.publish_progress();
            self.last_progress_at = Instant::now();
        }

        if self.last_media_at.elapsed() >= Duration::from_secs(1) {
            self.publish_media();
            self.last_media_at = Instant::now();
        }

        if !switched && empty {
            if let Some(_) = self.queue.completion_next() {
                let _ = self.play_current(true, 0, true);
            }
            return;
        }

        if !switched
            && self.preloaded.is_none()
            && self.preload_failed_for != self.current.as_ref().map(|song| song.id)
            && self.duration_ms > 0
            && self.duration_ms.saturating_sub(self.position_ms) <= PRELOAD_AHEAD.as_millis() as u64
        {
            if let Err(error) = self.preload_next() {
                log::warn!("failed to preload next track: {error}");
                self.preload_failed_for = self.current.as_ref().map(|song| song.id);
            }
        }
    }

    fn preload_next(&mut self) -> Result<(), AppError> {
        let Some(index) = self.queue.peek_completion_next() else {
            return Ok(());
        };
        let Some(record) = self.queue.records.get(index).cloned() else {
            return Ok(());
        };
        let Some(audio) = self.audio.as_mut() else {
            return Ok(());
        };
        let Some(signal) = self.signal.as_ref() else {
            return Ok(());
        };
        let duration = audio
            .enqueue(Path::new(&record.uri), record.id, signal)
            .map_err(|error| AppError::new("audio", error))?;
        self.preloaded = Some(Preloaded {
            index,
            song_id: record.id,
            duration,
        });
        log::info!(
            "gapless preloaded: {} (queue index {})",
            record.title,
            index
        );
        Ok(())
    }

    fn record_play(&self, song_id: i64) {
        match self.db.record_play(song_id) {
            Ok(()) => {
                let _ = self
                    .app
                    .emit("history://changed", HistoryPayload { song_id });
            }
            Err(error) => log::warn!("record play failed: {error}"),
        }
    }

    fn publish_state(&self) {
        let snapshot = PlayerSnapshot {
            current_song: self.queue.current_record().map(SongDto::from),
            queue: self
                .queue
                .records
                .iter()
                .map(SongDto::from)
                .collect::<Vec<_>>(),
            current_index: self.queue.current,
            is_playing: self.is_playing,
            mode: self.queue.mode,
            volume: self.volume,
            source: self.queue.source.clone(),
            position_ms: self.position_ms,
            duration_ms: self.duration_ms,
            audio_error: self.audio_error.clone(),
        };
        if let Ok(mut shared) = self.shared.lock() {
            *shared = snapshot.clone();
        }
        self.persist();
        let _ = self.app.emit("player://state", snapshot);
        self.publish_media();
    }

    fn publish_progress(&self) {
        if let Ok(mut shared) = self.shared.lock() {
            shared.position_ms = self.position_ms;
            shared.duration_ms = self.duration_ms;
        }
        let _ = self.app.emit(
            "player://progress",
            ProgressPayload {
                position_ms: self.position_ms,
                duration_ms: self.duration_ms,
            },
        );
    }

    fn publish_media(&self) {
        let Some(song) = self.queue.current_record() else {
            crate::media::clear(self.app.clone());
            return;
        };
        crate::media::sync(
            self.app.clone(),
            crate::media::MediaSnapshot {
                song_id: song.id,
                title: song.title.clone(),
                artist: song.artist.clone(),
                album: song.album.clone(),
                duration_ms: self.duration_ms,
                position_ms: self.position_ms,
                is_playing: self.is_playing,
            },
        );
    }
}
