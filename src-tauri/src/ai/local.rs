use super::model::{AiItem, AiRecommendationResult};
use crate::models::SongDto;
use rand::seq::SliceRandom;
use std::collections::{HashMap, HashSet};

pub fn recommend(
    catalog: &[SongDto],
    recent: &HashMap<i64, i64>,
    top_artists: &[String],
    count: usize,
    notice: &str,
    now: i64,
) -> AiRecommendationResult {
    let target = count.min(catalog.len());
    let top: HashSet<String> = top_artists
        .iter()
        .map(|artist| artist.trim().to_lowercase())
        .filter(|artist| !artist.is_empty())
        .collect();
    let mut familiar: Vec<&SongDto> = catalog
        .iter()
        .filter(|song| top.contains(&song.artist.trim().to_lowercase()))
        .collect();
    let mut fresh: Vec<&SongDto> = catalog
        .iter()
        .filter(|song| !top.contains(&song.artist.trim().to_lowercase()))
        .collect();
    let mut rng = rand::rng();
    // 常听歌手里优先收藏、少播、近期没怎么听过的冷门歌，避免兜底结果只是播放最多的一批歌
    let mut scored: Vec<(f64, &SongDto)> = familiar
        .into_iter()
        .map(|song| {
            let played = recent.get(&song.id).copied().unwrap_or(0);
            let mut score = if song.favorite { 10.0 } else { 0.0 };
            score -= song.play_count.min(60) as f64 * 0.35;
            score -= played as f64 * 6.0;
            score += rand::random::<f64>() * 4.0;
            (score, song)
        })
        .collect();
    scored.sort_by(|left, right| right.0.total_cmp(&left.0));
    familiar = scored.into_iter().map(|(_, song)| song).collect();
    fresh.shuffle(&mut rng);

    let familiar_target = (target / 2).max(1);
    let mut selected: Vec<&SongDto> = Vec::new();
    let mut seen = HashSet::new();
    let mut artists: HashMap<String, usize> = HashMap::new();

    take_from(
        &familiar,
        familiar_target,
        recent,
        &mut selected,
        &mut seen,
        &mut artists,
    );
    take_from(
        &fresh,
        target.saturating_sub(selected.len()),
        recent,
        &mut selected,
        &mut seen,
        &mut artists,
    );
    if selected.len() < target {
        let mut rest: Vec<&SongDto> = catalog
            .iter()
            .filter(|song| !seen.contains(&song.id))
            .collect();
        rest.shuffle(&mut rng);
        take_from(
            &rest,
            target - selected.len(),
            &HashMap::new(),
            &mut selected,
            &mut seen,
            &mut artists,
        );
    }

    let items = selected
        .into_iter()
        .map(|song| {
            let familiar_artist = top.contains(&song.artist.trim().to_lowercase());
            let reason = if !song.artist.trim().is_empty() && familiar_artist {
                format!("你常听的艺术家 {}", song.artist)
            } else if !song.artist.trim().is_empty() {
                "为你推荐的新鲜歌曲".to_string()
            } else {
                "从你的本地曲库中挑选".to_string()
            };
            AiItem {
                song_id: song.id,
                title: song.title.clone(),
                artist: song.artist.clone(),
                reason,
                duration_ms: song.duration_ms,
            }
        })
        .collect();
    let items = super::spread_by_artist(items);

    AiRecommendationResult {
        summary: notice.to_string(),
        provider: "本机智能".to_string(),
        model: "本机引擎（离线）".to_string(),
        tags: Vec::new(),
        items,
        reasoning: String::new(),
        from_local: true,
        prompt_tokens: 0,
        completion_tokens: 0,
        total_tokens: 0,
        updated_at: now,
    }
}

fn take_from<'a>(
    pool: &[&'a SongDto],
    target: usize,
    recent: &HashMap<i64, i64>,
    selected: &mut Vec<&'a SongDto>,
    seen: &mut HashSet<i64>,
    artists: &mut HashMap<String, usize>,
) {
    if target == 0 {
        return;
    }
    let mut added = 0usize;
    for song in pool {
        if added >= target {
            break;
        }
        if seen.contains(&song.id) {
            continue;
        }
        if recent.get(&song.id).copied().unwrap_or(0) >= 2 {
            continue;
        }
        let artist_key = song.artist.trim().to_lowercase();
        if !artist_key.is_empty() && artists.get(&artist_key).copied().unwrap_or(0) >= 2 {
            continue;
        }
        if !artist_key.is_empty() {
            *artists.entry(artist_key).or_insert(0) += 1;
        }
        seen.insert(song.id);
        selected.push(song);
        added += 1;
    }
}
