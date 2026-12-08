use crate::models::SongDto;

pub fn build_system_prompt(count: usize, theme: &str, custom_prompt: &str) -> String {
    let theme_line = if theme.trim().is_empty() {
        "结合听歌偏好综合推荐，兼顾熟悉与新鲜，可推荐近期没听过的歌。".to_string()
    } else {
        format!("推荐主题：「{}」，请围绕该主题挑选。", theme.trim())
    };
    let custom = if custom_prompt.trim().is_empty() {
        String::new()
    } else {
        format!(
            "\n【用户额外偏好（不得违反上述多样性与曲库约束）】{}",
            custom_prompt.trim()
        )
    };
    format!(
        "你是一名本地音乐推荐助手。附件（或下方提供）是我的本地曲库文件，\
每行格式：id|歌名|歌手|专辑|总播放次数。\n\
【任务】从曲库文件中挑选 {count} 首歌曲。{theme_line}\n\
【硬性规则】\n\
1) 只能从曲库文件中挑选歌曲，输出 id 必须来自曲库文件，禁止编造曲库外的歌曲；\n\
2) 歌名、歌手保持原文，不要改写、纠错或补充；\n\
3) 推荐结果不得重复（同名视为重复）；\n\
4) 同一歌手最多推荐 2 首；当推荐数不少于 10 时，至少 40% 的歌曲来自「常听歌手」之外的歌手，兼顾熟悉与新鲜；\n\
5) 优先推荐播放次数较少、近期没怎么听过的歌，兼顾熟悉与新鲜；\n\
6) 每首歌给出一句话中文推荐理由。\n\
【输出格式】只输出 JSON，不要输出 Markdown、代码块或任何多余文字：\n\
{{\"summary\":\"总体推荐语\",\"provider\":\"你的模型名称\",\"items\":[{{\"id\":歌曲id(数字),\"reason\":\"推荐理由\"}}]}}{custom}"
    )
}

pub fn sanitize_field(value: &str) -> String {
    value
        .replace(['\r', '\n'], " ")
        .replace('|', "/")
        .trim()
        .to_string()
}

pub fn build_catalog_rows(songs: &[SongDto]) -> String {
    songs
        .iter()
        .map(|song| {
            let title = sanitize_field(if song.title.trim().is_empty() {
                "未知歌曲"
            } else {
                &song.title
            });
            let artist = sanitize_field(if song.artist.trim().is_empty() {
                "未知艺术家"
            } else {
                &song.artist
            });
            let album = sanitize_field(if song.album.trim().is_empty() {
                "-"
            } else {
                &song.album
            });
            format!(
                "{}|{}|{}|{}|{}",
                song.id, title, artist, album, song.play_count
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn build_library_text(songs: &[SongDto]) -> String {
    format!(
        "# AI本地音乐曲库\n# 每行：id|歌名|歌手|专辑|总播放次数\n{}",
        build_catalog_rows(songs)
    )
}

pub fn build_user_message(songs: &[SongDto]) -> String {
    format!("【本地曲库文件】\n{}", build_library_text(songs))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(id: i64) -> SongDto {
        SongDto {
            id,
            title: "歌|名".to_string(),
            artist: "歌手".to_string(),
            album: "专辑".to_string(),
            duration_ms: 0,
            favorite: false,
            play_count: 3,
        }
    }

    #[test]
    fn catalog_escapes_pipes_and_headers() {
        let text = build_library_text(&[song(7)]);
        assert!(text.contains("7|歌/名|歌手|专辑|3"));
        assert!(text.starts_with("# AI本地音乐曲库"));
    }

    #[test]
    fn prompt_contains_count_and_custom_rules() {
        let prompt = build_system_prompt(20, "夜跑", "不要推荐英文歌");
        assert!(prompt.contains("挑选 20 首"));
        assert!(prompt.contains("推荐主题：「夜跑」"));
        assert!(prompt.contains("不要推荐英文歌"));
    }
}
