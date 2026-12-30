use crate::classes::base_command::{Command, Group};
use crate::classes::panda_message_event::Ctx;
use crate::utils::util::colors;
use async_trait::async_trait;
use super::*;

const PLAYLIST_NOT_SUPPORTED: &str = "プレイリストには対応していません。動画の URL を入力してください。";

/// プレイリストに関するクエリパラメータ
const PLAYLIST_PARAMS: [&str; 4] = ["list", "index", "start_radio", "pp"];

/// パスに動画 ID を含む URL の形式
const VIDEO_PATHS: [&str; 3] = ["/shorts/", "/live/", "/embed/"];

/// YouTube の URL からプレイリスト関連のパラメータ (list, index など) を取り除く。
/// プレイリスト自体を指している URL (動画を含まないもの) の場合は None を返す。
/// YouTube 以外の URL はそのまま返す。
fn strip_playlist(url: &str) -> Option<String> {
    let Ok(parsed) = url::Url::parse(url) else { return Some(url.to_string()) };
    let Some(host) = parsed.host_str().map(|h| h.to_lowercase()) else { return Some(url.to_string()) };
    if host != "youtu.be" && host != "youtube.com" && !host.ends_with(".youtube.com") {
        return Some(url.to_string());
    }
    let query = parsed.query().unwrap_or("");
    let params: Vec<&str> = query.split('&').filter(|p| !p.is_empty()).collect();
    let key = |p: &str| p.split('=').next().unwrap_or("").to_string();
    let kept: Vec<&str> = params.iter().copied().filter(|p| !PLAYLIST_PARAMS.contains(&key(p).as_str())).collect();
    let path = parsed.path();
    let has_list = params.iter().any(|p| key(p) == "list") || path == "/playlist";
    let has_video = (host == "youtu.be" && path.len() > 1) || kept.iter().any(|p| key(p) == "v") || VIDEO_PATHS.iter().any(|p| path.starts_with(p));
    if !has_video {
        // 動画を含まない: プレイリストならば対象外、それ以外 (チャンネルなど) は従来通り読み込みを試みる
        return if has_list { None } else { Some(url.to_string()) };
    }
    if kept.len() == params.len() {
        return Some(url.to_string());
    }
    let base = url.split('#').next().unwrap_or("").split('?').next().unwrap_or("");
    Some(if kept.is_empty() { base.to_string() } else { format!("{base}?{}", kept.join("&")) })
}

pub struct Play;

#[async_trait]
impl Command for Play {
    fn command(&self) -> &'static str {
        "!play"
    }
    fn aliases(&self) -> &'static [&'static str] {
        &["!p"]
    }
    fn description(&self) -> Option<&'static str> {
        Some("曲を追加/再生")
    }
    fn group(&self) -> Group {
        Group::Youtube
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("play").description("曲を追加/再生").add_option(CreateCommandOption::new(CommandOptionType::String, "url", "YouTube, Twitch, Bandcamp の URL を入力").required(true)))
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        let app = &ctx.app;
        let arguments: Vec<String> = if ctx.is_slash() { vec!["!play".into(), ctx.slash_option("url").unwrap_or_default()] } else { args.to_vec() };
        if arguments.len() <= 1 {
            let help = super::youtube_help_command::Help.embed(ctx).colour(color(colors::RED)).author(CreateEmbedAuthor::new(format!("使用方法: {} <YouTube, Twitch, Bandcamp>", arguments.first().cloned().unwrap_or_default()))).description("🎵 Music Bot 機能コマンド一覧 / ヘルプ");
            ctx.say_embed(help).await;
            return;
        }
        let url = arguments[1].clone();
        // ローカルファイルを再生できないように、http(s) の URL 以外 (ファイルのパスなど) は受け付けない
        if !url.starts_with("http://") && !url.starts_with("https://") {
            ctx.say("検索機能を使用することはできません。URL を入力してください。").await;
            return;
        }
        let Some(voice_channel) = ctx.voice_channel() else {
            ctx.say("ボイスチャンネルに接続してください。").await;
            return;
        };
        // プレイリストには対応していない (YouTube へのリクエストが増えてレートリミットに掛かりやすくなるため)。
        // 動画の URL についているプレイリストの指定は無視して、その動画だけを再生する
        let Some(video_url) = strip_playlist(&url) else {
            ctx.say(PLAYLIST_NOT_SUPPORTED).await;
            return;
        };
        let message = ctx.say_embed(CreateEmbed::new().colour(color(colors::RED)).author(CreateEmbedAuthor::new("準備しています..."))).await;

        let joined = app.songbird.get(ctx.guild_id).is_some() && app.bot_voice_channel(ctx.guild_id) == Some(voice_channel);
        if !joined {
            if let Err(e) = app.join_voice(ctx.guild_id, voice_channel, true).await {
                tracing::warn!("[Music] ボイスチャンネルに参加できませんでした: {e}");
                edit_text(ctx, message, &format!("ボイスチャンネルに参加できませんでした。\n{e}")).await;
                return;
            }
        }
        match app.music.resolve_url(app, &video_url).await {
            Ok((meta, input)) => {
                let footer = "追加: !play, スキップ: !skip, シャッフル: !shuffle";
                let embed = CreateEmbed::new().colour(color(colors::RED)).field("🎵 タイトル", &meta.title, true).field("💿 アーティスト", &meta.author, true).footer(CreateEmbedFooter::new(footer));
                {
                    let state = app.music.state(ctx.guild_id);
                    state.lock().await.previous = Some(meta.clone());
                }
                app.music.play(app, ctx.guild_id, meta, Some(input)).await;
                if let Some(mut m) = message {
                    let _ = m.edit(ctx.http(), EditMessage::new().embed(embed)).await;
                }
            }
            Err(e) => {
                tracing::warn!("[Music] 曲を読み込めませんでした: {url} ({e:#})");
                edit_text(ctx, message, &format!("曲を読み込めませんでした。\n{e}")).await;
            }
        }
    }
}

async fn edit_text(ctx: &Ctx, message: Option<Message>, text: &str) {
    match message {
        Some(mut m) => {
            let _ = m.edit(ctx.http(), EditMessage::new().content(text).embeds(Vec::new())).await;
        }
        None => {
            ctx.say(text).await;
        }
    }
}
