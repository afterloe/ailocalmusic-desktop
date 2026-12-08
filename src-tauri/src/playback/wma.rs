#![cfg(windows)]

use rodio::source::SeekError;
use rodio::{ChannelCount, SampleRate, Source};
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;
use windows::Win32::Media::MediaFoundation::{
    IMFMediaType, IMFSourceReader, MF_MT_AUDIO_BITS_PER_SAMPLE, MF_MT_AUDIO_BLOCK_ALIGNMENT,
    MF_MT_AUDIO_NUM_CHANNELS, MF_MT_AUDIO_SAMPLES_PER_SECOND, MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE,
    MF_PD_DURATION, MF_SOURCE_READER_ALL_STREAMS, MF_SOURCE_READER_FIRST_AUDIO_STREAM,
    MF_SOURCE_READER_MEDIASOURCE, MF_SOURCE_READERF_ENDOFSTREAM, MF_SOURCE_READERF_ERROR,
    MF_VERSION, MFAudioFormat_Float, MFAudioFormat_PCM, MFCreateMediaType,
    MFCreateSourceReaderFromURL, MFMediaType_Audio, MFStartup,
};
use windows::Win32::System::Com::StructuredStorage::{
    PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0,
};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::System::Variant::{VT_I8, VT_UI8};
use windows::core::{GUID, PCWSTR};

/// Media Foundation is process-global; initialize it lazily on the playback
/// thread the first time a WMA file is opened.
static MF_READY: OnceLock<Result<(), String>> = OnceLock::new();

pub fn init_thread() {
    // The player owns a dedicated thread. Media Foundation (like most COM
    // APIs) is happier in an MTA; ignore RPC_E_CHANGED_MODE because Tauri may
    // already have initialized the thread and the source reader still works.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let result = MF_READY.get_or_init(|| unsafe {
        MFStartup(MF_VERSION, 0).map_err(|error| format!("Media Foundation 启动失败：{error}"))
    });
    if let Err(error) = result {
        log::warn!("{error}");
    }
}

/// WMA decoder backed by Windows Media Foundation's synchronous source reader.
///
/// The source reader handles ASF/WMA containers as well as the installed WMA
/// codecs (WMA v1/v2, Pro and Lossless where the OS provides them). It is
/// created and consumed on the player thread only; the `unsafe impl Send` below
/// documents that ownership contract because the underlying COM interface is
/// not marked `Send` by the bindings.
pub struct WmaSource {
    reader: IMFSourceReader,
    sample_rate: u32,
    channels: u16,
    bits_per_sample: u16,
    is_float: bool,
    duration_ms: u64,
    pending: Vec<f32>,
    pending_index: usize,
    eof: bool,
}

unsafe impl Send for WmaSource {}

impl WmaSource {
    pub fn open(path: &Path) -> Result<Self, String> {
        init_thread();
        if let Some(Err(error)) = MF_READY.get() {
            return Err(error.clone());
        }
        unsafe {
            let wide: Vec<u16> = path
                .as_os_str()
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            let reader = MFCreateSourceReaderFromURL(PCWSTR(wide.as_ptr()), None)
                .map_err(|error| format!("无法打开 WMA 文件：{error}"))?;
            reader
                .SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)
                .map_err(|error| format!("无法选择 WMA 音频流：{error}"))?;
            reader
                .SetStreamSelection(MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32, true)
                .map_err(|error| format!("无法选择 WMA 音频流：{error}"))?;

            let output_type: IMFMediaType =
                MFCreateMediaType().map_err(|error| format!("无法创建音频类型：{error}"))?;
            output_type
                .SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)
                .map_err(|error| format!("无法配置音频类型：{error}"))?;
            output_type
                .SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM)
                .map_err(|error| format!("无法配置 PCM 输出：{error}"))?;
            // Ask for 16-bit PCM; MF inserts its converter when the native WMA
            // output has a different depth.
            output_type
                .SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)
                .map_err(|error| format!("无法配置 PCM 位深：{error}"))?;
            reader
                .SetCurrentMediaType(
                    MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32,
                    None,
                    &output_type,
                )
                .map_err(|error| format!("WMA 解码器不支持 PCM 输出：{error}"))?;

            let media_type = reader
                .GetCurrentMediaType(MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32)
                .map_err(|error| format!("无法读取 WMA 输出格式：{error}"))?;
            let sample_rate = media_type
                .GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND)
                .unwrap_or(44_100);
            let channels = media_type.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS).unwrap_or(2) as u16;
            let bits_per_sample = media_type
                .GetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE)
                .unwrap_or(16) as u16;
            let block_alignment = media_type
                .GetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT)
                .unwrap_or(0);
            let subtype = media_type.GetGUID(&MF_MT_SUBTYPE).unwrap_or(GUID::zeroed());
            let is_float = subtype == MFAudioFormat_Float;
            let duration_ms = read_duration(&reader);

            log::info!(
                "WMA source: {} Hz, {} ch, {} bit{}, {} ms, block={}",
                sample_rate,
                channels,
                bits_per_sample,
                if is_float { " float" } else { "" },
                duration_ms,
                block_alignment
            );

            Ok(Self {
                reader,
                sample_rate: sample_rate.max(1),
                channels: channels.max(1),
                bits_per_sample: if is_float { 32 } else { bits_per_sample.max(8) },
                is_float,
                duration_ms,
                pending: Vec::new(),
                pending_index: 0,
                eof: false,
            })
        }
    }

    pub fn duration(&self) -> Option<Duration> {
        (self.duration_ms > 0).then(|| Duration::from_millis(self.duration_ms))
    }

    fn read_chunk(&mut self) -> Result<(), String> {
        unsafe {
            loop {
                let mut actual_stream = 0u32;
                let mut flags = 0u32;
                let mut timestamp = 0i64;
                let mut sample = None;
                self.reader
                    .ReadSample(
                        MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32,
                        0,
                        Some(&mut actual_stream),
                        Some(&mut flags),
                        Some(&mut timestamp),
                        Some(&mut sample),
                    )
                    .map_err(|error| format!("读取 WMA 数据失败：{error}"))?;
                if flags & (MF_SOURCE_READERF_ERROR.0 as u32) != 0 {
                    return Err("WMA 解码器报告流错误".to_string());
                }
                if flags & (MF_SOURCE_READERF_ENDOFSTREAM.0 as u32) != 0 {
                    self.eof = true;
                    return Ok(());
                }
                let Some(sample) = sample else {
                    continue;
                };
                let buffer = sample
                    .ConvertToContiguousBuffer()
                    .map_err(|error| format!("无法读取 WMA 采样缓冲：{error}"))?;
                let mut data = std::ptr::null_mut();
                let mut length = 0u32;
                buffer
                    .Lock(&mut data, None, Some(&mut length))
                    .map_err(|error| format!("无法锁定 WMA 采样缓冲：{error}"))?;
                let bytes = std::slice::from_raw_parts(data, length as usize);
                let converted = convert_to_f32(bytes, self.bits_per_sample, self.is_float);
                let unlock_result = buffer.Unlock();
                unlock_result.map_err(|error| format!("无法释放 WMA 采样缓冲：{error}"))?;
                self.pending = converted;
                self.pending_index = 0;
                if !self.pending.is_empty() {
                    return Ok(());
                }
            }
        }
    }

    fn seek_ms(&mut self, position_ms: u64) -> Result<(), String> {
        let target = if self.duration_ms > 0 {
            position_ms.min(self.duration_ms)
        } else {
            position_ms
        };
        let value = PROPVARIANT {
            Anonymous: PROPVARIANT_0 {
                Anonymous: std::mem::ManuallyDrop::new(PROPVARIANT_0_0 {
                    vt: VT_I8,
                    wReserved1: 0,
                    wReserved2: 0,
                    wReserved3: 0,
                    Anonymous: PROPVARIANT_0_0_0 {
                        hVal: target.saturating_mul(10_000) as i64,
                    },
                }),
            },
        };
        unsafe {
            self.reader
                .SetCurrentPosition(&GUID::zeroed(), &value)
                .map_err(|error| format!("WMA 跳转失败：{error}"))?;
        }
        self.pending.clear();
        self.pending_index = 0;
        self.eof = false;
        Ok(())
    }
}

impl Iterator for WmaSource {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        loop {
            if self.pending_index < self.pending.len() {
                let sample = self.pending[self.pending_index];
                self.pending_index += 1;
                return Some(sample);
            }
            if self.eof {
                return None;
            }
            if let Err(error) = self.read_chunk() {
                log::warn!("WMA playback stopped: {error}");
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

impl Source for WmaSource {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        ChannelCount::new(self.channels).unwrap_or(ChannelCount::new(2).unwrap())
    }

    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(self.sample_rate).unwrap_or(SampleRate::new(44_100).unwrap())
    }

    fn total_duration(&self) -> Option<Duration> {
        self.duration()
    }

    fn try_seek(&mut self, position: Duration) -> Result<(), SeekError> {
        self.seek_ms(position.as_millis() as u64)
            .map_err(|error| SeekError::Other(std::sync::Arc::new(std::io::Error::other(error))))
    }
}

unsafe fn read_duration(reader: &IMFSourceReader) -> u64 {
    // The duration is a presentation attribute of the media source. Some
    // decoders also expose it on the audio stream, so try both.
    for stream in [
        MF_SOURCE_READER_MEDIASOURCE.0 as u32,
        MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32,
    ] {
        let Ok(value) = (unsafe { reader.GetPresentationAttribute(stream, &MF_PD_DURATION) })
        else {
            continue;
        };
        // PROPVARIANT is a union; only read the u64 arm when the type tag says so.
        let duration = unsafe {
            let anonymous = &value.Anonymous.Anonymous;
            if anonymous.vt != VT_UI8 {
                0
            } else {
                anonymous.Anonymous.uhVal / 10_000
            }
        };
        if duration > 0 {
            return duration;
        }
    }
    0
}

fn convert_to_f32(bytes: &[u8], bits: u16, is_float: bool) -> Vec<f32> {
    if is_float && bits == 32 {
        return bytes
            .chunks_exact(4)
            .map(|chunk| f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
            .collect();
    }
    match bits {
        8 => bytes
            .iter()
            .map(|value| (*value as f32 - 128.0) / 128.0)
            .collect(),
        16 => bytes
            .chunks_exact(2)
            .map(|chunk| i16::from_le_bytes([chunk[0], chunk[1]]) as f32 / 32_768.0)
            .collect(),
        24 => bytes
            .chunks_exact(3)
            .map(|chunk| {
                let raw =
                    i32::from(chunk[0]) | (i32::from(chunk[1]) << 8) | (i32::from(chunk[2]) << 16);
                let signed = if raw & 0x80_0000 != 0 {
                    raw | !0xFF_FFFF
                } else {
                    raw
                };
                signed as f32 / 8_388_608.0
            })
            .collect(),
        32 => bytes
            .chunks_exact(4)
            .map(|chunk| {
                i32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) as f32
                    / 2_147_483_648.0
            })
            .collect(),
        _ => {
            log::warn!("unsupported WMA PCM depth {bits}, dropping frame");
            Vec::new()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_wma_fixture() {
        let path = match std::env::var("AILOCALMUSIC_WMA_SAMPLE") {
            Ok(value) => std::path::PathBuf::from(value),
            Err(_) => Path::new(env!("CARGO_MANIFEST_DIR")).join("../.tmp/fixtures/short.wma"),
        };
        if !path.exists() {
            log::warn!("skipping WMA fixture test: {} is missing", path.display());
            return;
        }
        let mut source = WmaSource::open(&path).expect("open wma");
        assert!(source.sample_rate().get() >= 8_000);
        assert!(source.channels().get() >= 1);
        let duration = source.duration().expect("duration");
        assert!(
            duration.as_secs_f32() > 10.0,
            "unexpected duration: {duration:?}"
        );
        let mut decoded = 0usize;
        for _ in 0..48_000 {
            if source.next().is_some() {
                decoded += 1;
            }
        }
        assert!(decoded > 40_000, "decoded too few samples: {decoded}");

        source.try_seek(Duration::from_secs(5)).expect("seek wma");
        let mut after_seek = 0usize;
        for _ in 0..48_000 {
            if source.next().is_some() {
                after_seek += 1;
            }
        }
        assert!(
            after_seek > 40_000,
            "seek produced too few samples: {after_seek}"
        );
    }
}
