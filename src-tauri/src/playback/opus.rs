use opus_pure::{MAX_PACKET_SAMPLES, OggOpusReader, OpusDecoder, Trim};
use rodio::source::SeekError;
use rodio::{ChannelCount, SampleRate, Source};
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::Duration;

const OPUS_RATE: u32 = 48_000;

/// A streaming Ogg/Opus decoder.
///
/// Symphonia (and therefore rodio) does not ship an Opus decoder, so files
/// containing an Ogg Opus stream are decoded here with `opus-pure` and exposed
/// as a regular rodio `Source`. Decoding and end trimming are handled by
/// `opus-pure`, including the RFC 7845 pre-skip and end-trim.
pub struct OpusSource {
    path: PathBuf,
    reader: OggOpusReader<BufReader<File>>,
    decoder: OpusDecoder,
    trim: Trim,
    decoded: Vec<f32>,
    pending: Vec<f32>,
    pending_index: usize,
    channels: usize,
    position_frames: u64,
    total_frames: Option<u64>,
    eof: bool,
}

impl OpusSource {
    pub fn open(path: &Path) -> Result<Self, String> {
        let reader = open_reader(path)?;
        let head = reader.head().clone();
        if head.channel_count == 0 || head.channel_count > 2 {
            return Err(format!(
                "不支持的 Opus 声道数：{}（仅支持单声道/立体声）",
                head.channel_count
            ));
        }
        let channels = head.channel_count as usize;
        let decoder = head
            .decoder(OPUS_RATE as i32)
            .map_err(|error| format!("无法初始化 Opus 解码器：{error}"))?;
        let trim = Trim::new(&head, OPUS_RATE as i32, channels)
            .map_err(|error| format!("无法初始化 Opus 修剪器：{error}"))?;
        let total_frames = read_last_granule(path)
            .and_then(|granule| granule.checked_sub(u64::from(head.pre_skip)));
        let mut source = Self {
            path: path.to_path_buf(),
            reader,
            decoder,
            trim,
            decoded: vec![0.0; MAX_PACKET_SAMPLES * channels],
            pending: Vec::new(),
            pending_index: 0,
            channels,
            position_frames: 0,
            total_frames,
            eof: false,
        };
        source.fill_pending()?;
        // `pending` is filled once so a broken stream fails at open instead of
        // in the middle of playback.
        source.pending_index = 0;
        Ok(source)
    }

    pub fn duration(&self) -> Option<Duration> {
        self.total_frames
            .map(|frames| Duration::from_secs_f64(frames as f64 / OPUS_RATE as f64))
    }

    fn fill_pending(&mut self) -> Result<(), String> {
        while !self.eof {
            let Some(packet) = self
                .reader
                .read_packet()
                .map_err(|error| format!("读取 Opus 数据失败：{error}"))?
            else {
                self.eof = true;
                return Ok(());
            };
            let samples = self
                .decoder
                .decode(&packet.data, MAX_PACKET_SAMPLES, &mut self.decoded)
                .map_err(|error| format!("解码 Opus 帧失败：{error}"))?;
            let range = self.trim.keep_range(&packet, samples * self.channels);
            self.pending.clear();
            self.pending.extend_from_slice(&self.decoded[range]);
            self.pending_index = 0;
            if !self.pending.is_empty() {
                return Ok(());
            }
        }
        Ok(())
    }

    fn reset(&mut self) -> Result<(), String> {
        let mut source = Self::open(&self.path)?;
        std::mem::swap(self, &mut source);
        Ok(())
    }

    fn seek_to_frames(&mut self, target_frames: u64) -> Result<(), String> {
        let target = self
            .total_frames
            .map(|total| target_frames.min(total))
            .unwrap_or(target_frames);
        self.reset()?;
        let mut remaining = target;
        while remaining > 0 {
            if self.pending_index >= self.pending.len() {
                self.fill_pending()?;
                if self.eof && self.pending.is_empty() {
                    break;
                }
            }
            let available = (self.pending.len() - self.pending_index) / self.channels;
            let take = available.min(remaining as usize);
            self.pending_index += take * self.channels;
            remaining -= take as u64;
            self.position_frames = target - remaining;
        }
        Ok(())
    }
}

impl Iterator for OpusSource {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        loop {
            if self.pending_index < self.pending.len() {
                let sample = self.pending[self.pending_index];
                self.pending_index += 1;
                if self.pending_index % self.channels == 0 {
                    self.position_frames += 1;
                }
                return Some(sample);
            }
            if self.eof {
                return None;
            }
            if let Err(error) = self.fill_pending() {
                log::warn!("Opus playback stopped: {error}");
                self.eof = true;
                return None;
            }
            if self.pending.is_empty() && self.eof {
                return None;
            }
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (0, None)
    }
}

impl Source for OpusSource {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        ChannelCount::new(self.channels as u16).unwrap_or(ChannelCount::new(2).unwrap())
    }

    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(OPUS_RATE).unwrap_or(SampleRate::new(48_000).unwrap())
    }

    fn total_duration(&self) -> Option<Duration> {
        self.duration()
    }

    fn try_seek(&mut self, position: Duration) -> Result<(), SeekError> {
        let frames = (position.as_secs_f64() * OPUS_RATE as f64).round() as u64;
        self.seek_to_frames(frames)
            .map_err(|error| SeekError::Other(std::sync::Arc::new(std::io::Error::other(error))))
    }
}

fn open_reader(path: &Path) -> Result<OggOpusReader<BufReader<File>>, String> {
    let file = File::open(path).map_err(|error| format!("无法打开 Opus 文件：{error}"))?;
    OggOpusReader::new(BufReader::new(file))
        .map_err(|error| format!("不是有效的 Ogg Opus 文件：{error}"))
}

fn read_last_granule(path: &Path) -> Option<u64> {
    const TAIL: u64 = 256 * 1024;
    let mut file = File::open(path).ok()?;
    let length = file.metadata().ok()?.len();
    let start = length.saturating_sub(TAIL);
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut tail = Vec::with_capacity((length - start) as usize);
    file.read_to_end(&mut tail).ok()?;
    let mut granule = None;
    let mut index = 0;
    while index + 14 <= tail.len() {
        if &tail[index..index + 4] == b"OggS" {
            let mut bytes = [0u8; 8];
            bytes.copy_from_slice(&tail[index + 6..index + 14]);
            let value = i64::from_le_bytes(bytes);
            // A page with granule -1 is a continuation/setup page, not a
            // position marker.
            if value >= 0 {
                granule = Some(value as u64);
            }
        }
        index += 1;
    }
    granule
}

/// True when the file starts with an Ogg Opus identification header.
pub fn looks_like_opus(path: &Path) -> bool {
    let extension = path
        .extension()
        .map(|value| value.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if extension == "opus" {
        return true;
    }
    if extension != "ogg" && extension != "oga" {
        return false;
    }
    let Ok(mut file) = File::open(path) else {
        return false;
    };
    let mut head = [0u8; 64 * 1024];
    let Ok(read) = file.read(&mut head) else {
        return false;
    };
    head[..read]
        .windows(b"OpusHead".len())
        .any(|window| window == b"OpusHead")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../.tmp/fixtures/short.opus")
    }

    #[test]
    fn decodes_ogg_opus_fixture() {
        let path = fixture();
        if !path.exists() {
            log::warn!("skipping Opus fixture test: {} is missing", path.display());
            return;
        }
        assert!(looks_like_opus(&path));
        let mut source = OpusSource::open(&path).expect("open opus");
        let duration = source.duration().expect("duration");
        assert!(
            duration.as_secs_f32() > 10.0 && duration.as_secs_f32() < 20.0,
            "unexpected duration: {duration:?}"
        );
        let mut samples = 0usize;
        while let Some(sample) = source.next() {
            assert!(sample.is_finite());
            samples += 1;
        }
        let channels = source.channels().get() as usize;
        let seconds = samples as f64 / (source.sample_rate().get() as f64 * channels as f64);
        assert!(seconds > 10.0, "decoded only {seconds:.2}s");
    }

    #[test]
    fn seeking_rebuilds_the_stream() {
        let path = fixture();
        if !path.exists() {
            return;
        }
        let mut source = OpusSource::open(&path).expect("open opus");
        source.try_seek(Duration::from_secs(5)).expect("seek opus");
        let mut samples = 0usize;
        for _ in 0..48_000 {
            if source.next().is_some() {
                samples += 1;
            }
        }
        assert!(samples > 40_000, "seek produced too few samples: {samples}");
    }
}
