//! 「ダウンロード」のリアクション (YouTube の動画を mp3 にして送る)。

use crate::app::App;
use crate::utils::util::colors;
use serenity::all::*;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

/// ダウンロードできる動画の最大の長さ (秒)
const MAX_DURATION_SECONDS: f64 = 60.0 * 8.0;
const LOADING_URL: &str = "https://static.simplyrin.net/gif/loading.gif?id=1";
const DOWNLOADING_URL: &str = "https://static.simplyrin.net/gif/download.gif?id=1";
const UPLOADING_URL: &str = "https://static.simplyrin.net/gif/upload.gif?id=1";

/// YouTube の動画 ID。これ以外の文字列は yt-dlp に渡さない (オプションとして解釈される文字列を防ぐ)
fn is_video_id(id: &str) -> bool {
    id.len() == 11 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn extract_video_id(url: &str) -> String {
    let mut id = url.to_string();
    if id.contains("v=") {
        id = id.split("v=").nth(1).unwrap_or(&id).to_string();
        id = id.split('&').next().unwrap_or("").to_string();
    }
    for prefix in ["https://www.youtube.com/watch?v=", "https://youtu.be/", "http://youtu.be/", "http://www.youtube.com/watch?v="] {
        id = id.replace(prefix, "");
    }
    id = id.split('&').next().unwrap_or("").to_string();
    id = id.split('?').next().unwrap_or("").to_string();
    id.trim().to_string()
}

pub async fn on_reaction_add(app: &Arc<App>, reaction: &Reaction) {
    let Some(user_id) = reaction.user_id else { return };
    let is_bot = match &reaction.member {
        Some(m) => m.user.bot,
        None => user_id == app.bot_id(),
    };
    if is_bot {
        return;
    }
    let reaction_message = {
        let mut list = app.reaction_messages.lock();
        let Some(index) = list.iter().rposition(|m| m.message_id == reaction.message_id) else { return };
        let emoji_name = match &reaction.emoji {
            ReactionType::Custom { name, .. } => name.clone().unwrap_or_default(),
            ReactionType::Unicode(s) => s.clone(),
            _ => String::new(),
        };
        if emoji_name != list[index].emoji_name {
            return;
        }
        list.remove(index)
    };
    let channel = reaction_message.channel_id;
    let url = reaction_message.content.clone();
    let video_id = extract_video_id(&url);
    tracing::info!("[YouTube Download Task] Original: {url}, Replaced: {video_id}");
    if !is_video_id(&video_id) {
        tracing::info!("[YouTube Download Task] 動画 ID として扱えないため、中止しました。");
        return;
    }
    let user_name = match &reaction.member {
        Some(m) => m.user.name.clone(),
        None => user_id.to_user(app.http()).await.map(|u| u.name).unwrap_or_default(),
    };
    let folder = PathBuf::from("ytdl");
    let _ = std::fs::create_dir_all(&folder);
    let mp3 = folder.join(format!("{video_id}.mp3"));
    // yt-dlp の実行には時間がかかるので、別のタスクで動かす
    let app = app.clone();
    tokio::spawn(async move {
        if mp3.exists() {
            send_cached(&app, channel, &video_id, &mp3).await;
        } else {
            download(&app, channel, &user_name, &video_id, &folder, &mp3).await;
        }
    });
}

async fn send_cached(app: &Arc<App>, channel: ChannelId, video_id: &str, mp3: &std::path::Path) {
    let embed = ready_embed(app, video_id);
    let Ok(file) = CreateAttachment::path(mp3).await else { return };
    let message = match channel.send_message(app.http(), CreateMessage::new().add_file(file).embed(embed)).await {
        Ok(m) => m,
        Err(e) => {
            tracing::warn!("[YouTube Download Task] 送信できませんでした: {e}");
            return;
        }
    };
    tokio::time::sleep(Duration::from_secs(60 * 60 * 48)).await;
    let _ = message.delete(app.http()).await;
}

async fn download(app: &Arc<App>, channel: ChannelId, user: &str, video_id: &str, folder: &std::path::Path, mp3: &std::path::Path) {
    let tools = &app.tools;
    let video_url = format!("https://www.youtube.com/watch?v={video_id}");
    let progress = |text: &str, icon: &str| CreateEmbed::new().colour(Colour::new(colors::GREEN)).author(CreateEmbedAuthor::new(format!("{user} -> {text}")).icon_url(icon));
    let Ok(mut phase) = channel.send_message(app.http(), CreateMessage::new().embed(progress("準備しています...", LOADING_URL))).await else { return };

    // 1 日 1 回、yt-dlp の更新を確認する (更新があればここで入れ替える)
    tools.prepare_yt_dlp().await;
    // タイトル、長さ (秒)、長さ (表示用) を 1 行ずつ出力させる。通信は !play と同じ YouTube.Proxy を経由する
    let args: Vec<String> = ["--print", "%(title)s", "--print", "%(duration)s", "--print", "%(duration_string)s", "--", &video_url].iter().map(|s| s.to_string()).collect();
    let Some(info) = tools.run_yt_dlp(&args, Duration::from_secs(120)).await else {
        tracing::warn!("[YouTube Download Task] yt-dlp を使用できません。");
        fail(app, &mut phase, user, "ダウンロードの準備に失敗しました。").await;
        return;
    };
    if !info.success() || info.stdout.len() < 3 {
        tracing::warn!("[YouTube Download Task] 動画情報の取得に失敗しました: {}", info.describe_failure());
        fail(app, &mut phase, user, "動画の情報を取得できませんでした。").await;
        return;
    }
    let title = info.stdout[0].trim().to_string();
    let seconds = info.stdout[1].trim().parse::<f64>().ok();
    let duration = info.stdout[2].trim().to_string();
    tracing::info!("[YouTube Download Task] Title: {title}, Duration: {duration} ({seconds:?}s)");
    // ライブ配信などは長さを取得できない
    let Some(seconds) = seconds else {
        fail(app, &mut phase, user, "動画の長さを取得できませんでした。").await;
        return;
    };
    if seconds >= MAX_DURATION_SECONDS {
        fail(app, &mut phase, user, "動画が長すぎます！").await;
        return;
    }
    app.data.set(&format!("YouTube.{video_id}.Title"), title);
    app.data.set(&format!("YouTube.{video_id}.Duration"), duration);

    let _ = phase.edit(app.http(), EditMessage::new().embed(progress("ダウンロードしています...", DOWNLOADING_URL))).await;
    let output = std::path::absolute(folder.join(format!("{video_id}.%(ext)s"))).unwrap_or_else(|_| folder.join(format!("{video_id}.%(ext)s")));
    let args: Vec<String> = ["-f", "bestaudio", "-x", "--audio-format", "mp3", "--output", &output.to_string_lossy(), "--", &video_url].iter().map(|s| s.to_string()).collect();
    let result = tools.run_yt_dlp(&args, Duration::from_secs(600)).await;
    if !result.as_ref().map(|r| r.success()).unwrap_or(false) || !mp3.exists() {
        tracing::warn!("[YouTube Download Task] ダウンロードに失敗しました: {}", result.map(|r| r.describe_failure()).unwrap_or_else(|| "yt-dlp を起動できません".into()));
        fail(app, &mut phase, user, "ダウンロードに失敗しました。").await;
        return;
    }
    app.data.set(&format!("YouTube.{video_id}.Path"), std::path::absolute(mp3).unwrap_or_else(|_| mp3.to_path_buf()).to_string_lossy().into_owned());
    app.data.save_if_dirty();

    let _ = phase.edit(app.http(), EditMessage::new().embed(progress("送信しています...", UPLOADING_URL))).await;
    let ready = ready_embed(app, video_id);
    if let Ok(file) = CreateAttachment::path(mp3).await {
        if let Err(e) = channel.send_message(app.http(), CreateMessage::new().add_file(file).embed(ready)).await {
            tracing::warn!("[YouTube Download Task] 送信できませんでした: {e}");
            fail(app, &mut phase, user, "送信に失敗しました。").await;
            return;
        }
    }
    let _ = phase.delete(app.http()).await;
}

async fn fail(app: &App, phase: &mut Message, user: &str, reason: &str) {
    let embed = CreateEmbed::new().colour(Colour::new(colors::RED)).author(CreateEmbedAuthor::new(format!("{user} -> {reason}")));
    let _ = phase.edit(app.http(), EditMessage::new().embed(embed)).await;
}

/// ダウンロードしたファイルの案内用 Embed を作成する
fn ready_embed(app: &App, video_id: &str) -> CreateEmbed {
    let title = app.data.get_nonempty(&format!("YouTube.{video_id}.Title")).unwrap_or_else(|| "不明".into());
    let duration = app.data.get_nonempty(&format!("YouTube.{video_id}.Duration")).unwrap_or_else(|| "不明".into());
    CreateEmbed::new().colour(Colour::new(colors::GREEN)).author(CreateEmbedAuthor::new("ファイルが準備できました。")).field("タイトル", title, true).field("長さ", duration, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn video_id() {
        assert_eq!(extract_video_id("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=10"), "dQw4w9WgXcQ");
        assert_eq!(extract_video_id("https://youtu.be/dQw4w9WgXcQ?si=abc"), "dQw4w9WgXcQ");
        assert!(is_video_id("dQw4w9WgXcQ"));
        assert!(!is_video_id("--exec=evil"));
        assert!(!is_video_id("short"));
    }
}
