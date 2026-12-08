use rodio::{Decoder, Source};
use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::time::Duration;

use super::opus::{OpusSource, looks_like_opus};

pub struct DecodedAudio {
    pub source: Box<dyn Source<Item = f32> + Send>,
    /// Duration reported by the decoder. Used when the tag reader could not
    /// determine a duration (notably WMA, which lofty does not parse).
    pub duration: Option<Duration>,
}

pub fn open_audio(path: &Path) -> Result<DecodedAudio, String> {
    let extension = path
        .extension()
        .map(|value| value.to_string_lossy().to_lowercase())
        .unwrap_or_default();

    if extension == "wma" {
        return open_wma(path);
    }

    if extension == "opus" || (extension == "ogg" && looks_like_opus(path)) {
        let source = OpusSource::open(path).map_err(|error| format!("无法解码 Opus：{error}"))?;
        let duration = source.duration();
        return Ok(DecodedAudio {
            source: Box::new(source),
            duration,
        });
    }

    let file = File::open(path).map_err(|error| format!("无法打开音频文件：{error}"))?;
    let decoder = Decoder::try_from(BufReader::new(file))
        .map_err(|error| format!("无法解码音频：{error}"))?;
    let duration = decoder.total_duration();
    Ok(DecodedAudio {
        source: Box::new(decoder),
        duration,
    })
}

#[cfg(windows)]
fn open_wma(path: &Path) -> Result<DecodedAudio, String> {
    let source = super::wma::WmaSource::open(path)?;
    let duration = source.duration();
    Ok(DecodedAudio {
        source: Box::new(source),
        duration,
    })
}

#[cfg(not(windows))]
fn open_wma(_path: &Path) -> Result<DecodedAudio, String> {
    Err("WMA 播放仅支持 Windows（使用系统 Media Foundation 解码）".to_string())
}
