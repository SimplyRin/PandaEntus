//! 音楽 (YouTube / SoundCloud / Bandcamp など) のコマンド。

use crate::app::ReactionMessage;
use crate::command::{Command, Group, MatchType};
use crate::ctx::Ctx;
use crate::music::{update_voice_status, TrackStatus};
use crate::util::colors;
use async_trait::async_trait;
use serenity::all::*;
use std::sync::Arc;

pub fn commands() -> Vec<Arc<dyn Command>> {
    vec![
        Arc::new(Play),
        Arc::new(Stop),
        Arc::new(Disconnect),
        Arc::new(Pause),
        Arc::new(Resume),
        Arc::new(Skip),
        Arc::new(Volume),
        Arc::new(Loop),
        Arc::new(ForceLoop),
        Arc::new(NowPlaying),
        Arc::new(Queue),
        Arc::new(Shuffle),
        Arc::new(ClearPlaylist),
        Arc::new(Help),
        Arc::new(Download),
    ]
}

const NOT_PLAYING: &str = "現在何も再生していません。\n!play コマンドを利用して音楽を再生することができます。";
const NEED_VOICE: &str = "ボイスチャンネルに接続してください。";
const PLAYLIST_NOT_SUPPORTED: &str = "プレイリストには対応していません。動画の URL を入力してください。";

/// 音楽のコマンドは、通話に参加している人だけが使える。参加していなければ案内して false を返す。
async fn require_voice(ctx: &Ctx) -> bool {
    if ctx.voice_channel().is_none() {
        ctx.say(NEED_VOICE).await;
        return false;
    }
    true
}

/// 再生中の曲があるか。なければ案内して false を返す。
async fn require_playing(ctx: &Ctx) -> bool {
    if !ctx.app.music.is_playing(ctx.guild_id).await {
        ctx.say(NOT_PLAYING).await;
        return false;
    }
    true
}

/// 停止・切断のときに、ループなどの状態も初期化する
async fn reset_modes(ctx: &Ctx) {
    let state = ctx.app.music.state(ctx.guild_id);
    let mut st = state.lock().await;
    st.loop_track = None;
    st.force_loop = None;
    st.previous = None;
    st.user_paused = false;
}

fn color(c: u32) -> Colour {
    Colour::new(c)
}

// ---- play ----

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

struct Play;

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
            let help = Help.embed(ctx).colour(color(colors::RED)).author(CreateEmbedAuthor::new(format!("使用方法: {} <YouTube, Twitch, Bandcamp>", arguments.first().cloned().unwrap_or_default()))).description("🎵 Music Bot 機能コマンド一覧 / ヘルプ");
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

// ---- stop / disconnect ----

struct Stop;

#[async_trait]
impl Command for Stop {
    fn command(&self) -> &'static str {
        "!stop"
    }
    fn description(&self) -> Option<&'static str> {
        Some("再生中の曲を停止")
    }
    fn group(&self) -> Group {
        Group::Youtube
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("stop").description("再生中の曲を停止"))
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        let app = &ctx.app;
        if !require_voice(ctx).await || !require_playing(ctx).await {
            return;
        }
        app.music.stop_all(ctx.guild_id).await;
        reset_modes(ctx).await;
        update_voice_status(app, ctx.guild_id, None, TrackStatus::End).await;
        // 読み上げ中は、読み上げのために接続を残す
        if app.tts.get_session(ctx.guild_id).is_none() {
            app.leave_voice(ctx.guild_id).await;
        }
        ctx.say("停止しました。").await;
    }
}

struct Disconnect;

#[async_trait]
impl Command for Disconnect {
    fn command(&self) -> &'static str {
        "!disconnect"
    }
    fn description(&self) -> Option<&'static str> {
        Some("Bot を VC から切断")
    }
    fn group(&self) -> Group {
        Group::Youtube
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("disconnect").description("Bot を VC から切断"))
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        let app = &ctx.app;
        if !require_voice(ctx).await {
            return;
        }
        app.music.stop_all(ctx.guild_id).await;
        app.music.tts_clear(ctx.guild_id).await;
        reset_modes(ctx).await;
        update_voice_status(app, ctx.guild_id, None, TrackStatus::End).await;
        app.leave_voice(ctx.guild_id).await;
        ctx.say("切断しました。").await;
    }
}

// ---- pause / resume / skip ----

struct Pause;

#[async_trait]
impl Command for Pause {
    fn command(&self) -> &'static str {
        "!pause"
    }
    fn description(&self) -> Option<&'static str> {
        Some("再生中の曲を一時停止")
    }
    fn group(&self) -> Group {
        Group::Youtube
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("pause").description("再生中の曲を一時停止"))
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        if !require_voice(ctx).await || !require_playing(ctx).await {
            return;
        }
        ctx.app.music.pause(&ctx.app, ctx.guild_id).await;
        ctx.say("曲を一時停止しました。").await;
    }
}

struct Resume;

#[async_trait]
impl Command for Resume {
    fn command(&self) -> &'static str {
        "!resume"
    }
    fn description(&self) -> Option<&'static str> {
        Some("一時停止してる曲を再生")
    }
    fn group(&self) -> Group {
        Group::Youtube
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("resume").description("一時停止してる曲を再生"))
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        if !require_voice(ctx).await || !require_playing(ctx).await {
            return;
        }
        ctx.app.music.resume(&ctx.app, ctx.guild_id).await;
        ctx.say("一時停止している曲を再生します。").await;
    }
}

struct Skip;

#[async_trait]
impl Command for Skip {
    fn command(&self) -> &'static str {
        "!skip"
    }
    fn description(&self) -> Option<&'static str> {
        Some("再生中の曲をスキップ")
    }
    fn group(&self) -> Group {
        Group::Youtube
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("skip").description("再生中の曲をスキップ"))
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        ctx.say("スキップします。").await;
        ctx.app.music.next_track(&ctx.app, ctx.guild_id).await;
    }
}

// ---- volume ----

struct Volume;

#[async_trait]
impl Command for Volume {
    fn command(&self) -> &'static str {
        "!volume"
    }
    fn description(&self) -> Option<&'static str> {
        Some("ボリュームを調節")
    }
    fn group(&self) -> Group {
        Group::Youtube
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("volume").description("ボリュームを調節").add_option(CreateCommandOption::new(CommandOptionType::Integer, "音量", "1-100 で音量を調節").required(true).min_int_value(1).max_int_value(100)))
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        let arguments: Vec<String> = if ctx.is_slash() { vec!["!volume".into(), ctx.slash_option("音量").unwrap_or_default()] } else { args.to_vec() };
        if arguments.len() > 1 {
            if let Ok(volume) = arguments[1].parse::<i64>() {
                if (1..=100).contains(&volume) {
                    ctx.app.data.set(&format!("Guild.{}.Voice-Volume", ctx.guild_id.get()), volume);
                    ctx.app.data.save_if_dirty();
                    ctx.app.music.set_volume(&ctx.app, ctx.guild_id).await;
                    ctx.say(format!("ボリュームを {volume} に変更しました。")).await;
                    return;
                }
            }
        }
        ctx.say("使用方法: !volume <1-100>").await;
    }
}

// ---- loop ----

struct Loop;

#[async_trait]
impl Command for Loop {
    fn command(&self) -> &'static str {
        "!loop"
    }
    fn description(&self) -> Option<&'static str> {
        Some("再生中の曲をループ")
    }
    fn group(&self) -> Group {
        Group::Youtube
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("loop").description("再生中の曲をループ"))
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        let state = ctx.app.music.state(ctx.guild_id);
        let embed = {
            let mut st = state.lock().await;
            if st.loop_track.is_some() {
                st.loop_track = None;
                st.previous = None;
                CreateEmbed::new().colour(color(colors::RED)).description("🔁 ループ再生を無効にしました。")
            } else if let Some(previous) = st.previous.clone() {
                st.loop_track = Some(previous);
                CreateEmbed::new().colour(color(colors::GREEN)).description("🔁 ループ再生を有効にしました。")
            } else {
                CreateEmbed::new().colour(color(colors::RED)).description("ループ再生できる曲がありません。")
            }
        };
        ctx.say_embed(embed).await;
    }
}

struct ForceLoop;

#[async_trait]
impl Command for ForceLoop {
    fn command(&self) -> &'static str {
        "!forceloop"
    }
    fn description(&self) -> Option<&'static str> {
        Some("通話に Bot しか参加していない状態でもループ再生を続けます。")
    }
    fn group(&self) -> Group {
        Group::Youtube
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        let state = ctx.app.music.state(ctx.guild_id);
        let embed = {
            let mut st = state.lock().await;
            if st.force_loop.is_some() {
                st.force_loop = None;
                st.previous = None;
                CreateEmbed::new().colour(color(colors::RED)).description("🔁 強制ループ再生を無効にしました。")
            } else if let Some(previous) = st.previous.clone() {
                st.force_loop = Some(previous);
                CreateEmbed::new().colour(color(colors::GREEN)).description("🔁 強制ループ再生を有効にしました。")
            } else {
                CreateEmbed::new().colour(color(colors::RED)).description("ループ再生できる曲がありません。")
            }
        };
        ctx.say_embed(embed).await;
    }
}

// ---- nowplaying / queue ----

struct NowPlaying;

#[async_trait]
impl Command for NowPlaying {
    fn command(&self) -> &'static str {
        "!nowplaying"
    }
    fn aliases(&self) -> &'static [&'static str] {
        &["!np"]
    }
    fn description(&self) -> Option<&'static str> {
        Some("現在再生中の曲を確認")
    }
    fn group(&self) -> Group {
        Group::Youtube
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("nowplaying").description("現在再生中の曲を確認"))
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        let Some(np) = ctx.app.music.now_playing(ctx.guild_id).await else {
            ctx.say(NOT_PLAYING).await;
            return;
        };
        let position = np.position.as_secs_f64();
        let duration = np.meta.duration.map(|d| d.as_secs_f64()).unwrap_or(0.0);
        // 長さが不明なトラック (ライブ配信など) は 0% として扱う
        let progress = if duration > 0.0 { ((position / duration) * 100.0 * 100.0).floor() / 100.0 } else { 0.0 };
        let bar_length = 20usize;
        let bar_pos = ((progress / 5.0) as usize).min(bar_length - 1);
        let bar: String = (0..bar_length).map(|i| if i == bar_pos { '●' } else { '　' }).collect();
        let looping = ctx.app.music.state(ctx.guild_id).lock().await.loop_track.is_some();
        let prefix = if np.paused {
            "⏸"
        } else if looping {
            "🔁"
        } else {
            "▶"
        };
        let embed = CreateEmbed::new()
            .colour(color(colors::GREEN))
            .description(format!("{prefix} {} / {}: ~~{bar}~~", crate::util::format_millis(np.position.as_millis() as u64), crate::util::format_millis(np.meta.duration.map(|d| d.as_millis() as u64).unwrap_or(0))))
            .field("🎵 再生中の音楽", &np.meta.title, false)
            .field("💿 アーティスト/チャンネル", &np.meta.author, false)
            .field("🔗 リンク", np.meta.link(), false);
        ctx.say_embed(embed).await;
    }
}

struct Queue;

#[async_trait]
impl Command for Queue {
    fn command(&self) -> &'static str {
        "!queue"
    }
    fn aliases(&self) -> &'static [&'static str] {
        &["!playlist"]
    }
    fn description(&self) -> Option<&'static str> {
        Some("次に再生される曲を確認")
    }
    fn group(&self) -> Group {
        Group::Youtube
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("queue").description("次に再生される曲を確認"))
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        let state = ctx.app.music.state(ctx.guild_id);
        let (queue, loop_track) = {
            let st = state.lock().await;
            (st.queue.iter().map(|t| t.title.clone()).collect::<Vec<_>>(), st.loop_track.clone())
        };
        if let Some(at) = loop_track {
            let embed = CreateEmbed::new()
                .colour(color(colors::CYAN))
                .author(CreateEmbedAuthor::new("🔁 ループ再生が有効になっています。"))
                .description(format!("🎵 再生中の音楽: {}", at.title))
                .footer(CreateEmbedFooter::new("詳細: !nowplaying, ループ無効: !loop"));
            ctx.say_embed(embed).await;
            return;
        }
        if queue.is_empty() {
            ctx.say("次に再生が予定されている曲はありません。\n!play を使用することで、プレイリストに追加することができます。").await;
            return;
        }
        let mut embed = CreateEmbed::new();
        if let Some(np) = ctx.app.music.now_playing(ctx.guild_id).await {
            embed = embed.author(CreateEmbedAuthor::new(format!("🎵 再生中の音楽: {}", np.meta.title)));
        }
        let mut message = String::new();
        for (i, title) in queue.iter().enumerate() {
            message += &format!("**{}:** __{title}__\n", i + 1);
        }
        if message.chars().count() >= 1800 {
            message = message.chars().take(1800).collect();
        }
        embed = embed.description(message).colour(color(colors::CYAN)).footer(CreateEmbedFooter::new("追加: !play, スキップ: !skip, シャッフル: !shuffle"));
        ctx.say_embed(embed).await;
    }
}

struct Shuffle;

#[async_trait]
impl Command for Shuffle {
    fn command(&self) -> &'static str {
        "!shuffle"
    }
    fn description(&self) -> Option<&'static str> {
        Some("プレイリストをシャッフル")
    }
    fn group(&self) -> Group {
        Group::Youtube
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("shuffle").description("プレイリストをシャッフル"))
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        if !require_voice(ctx).await || !require_playing(ctx).await {
            return;
        }
        ctx.app.music.shuffle(ctx.guild_id).await;
        ctx.say("プレイリストをシャッフルしました。").await;
    }
}

struct ClearPlaylist;

#[async_trait]
impl Command for ClearPlaylist {
    fn command(&self) -> &'static str {
        "!clearplaylist"
    }
    fn aliases(&self) -> &'static [&'static str] {
        &["!cp"]
    }
    fn description(&self) -> Option<&'static str> {
        Some("プレイリストを削除")
    }
    fn group(&self) -> Group {
        Group::Youtube
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("clearplaylist").description("プレイリストを削除"))
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        ctx.app.music.clear_queue(ctx.guild_id).await;
        ctx.say_embed(CreateEmbed::new().colour(color(colors::GREEN)).description("プレイリストを削除しました。")).await;
    }
}

// ---- help ----

struct Help;

impl Help {
    fn embed(&self, ctx: &Ctx) -> CreateEmbed {
        let mut embed = CreateEmbed::new().author(CreateEmbedAuthor::new("🎵 Music Bot 機能コマンド一覧 / ヘルプ")).colour(color(colors::CYAN));
        for command in ctx.app.command_names(Group::Youtube) {
            let Some(description) = command.description() else { continue };
            let aliases = command.aliases();
            let name = if aliases.is_empty() { command.command().to_string() } else { format!("{} ({})", command.command(), aliases.join(", ")) };
            embed = embed.field(name, description, true);
        }
        embed
    }
}

#[async_trait]
impl Command for Help {
    fn command(&self) -> &'static str {
        "!ythelp"
    }
    fn aliases(&self) -> &'static [&'static str] {
        &["!youtube"]
    }
    fn description(&self) -> Option<&'static str> {
        Some("Music Bot のヘルプを表示")
    }
    fn group(&self) -> Group {
        Group::Youtube
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("ythelp").description("Music Bot のヘルプを表示"))
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        ctx.say_embed(self.embed(ctx)).await;
    }
}

// ---- 「ダウンロード」のリアクション ----

struct Download;

#[async_trait]
impl Command for Download {
    fn command(&self) -> &'static str {
        "https://www.youtube.com/watch?v="
    }
    fn aliases(&self) -> &'static [&'static str] {
        &["https://youtu.be/", "https://soundcloud.com/"]
    }
    fn match_type(&self) -> MatchType {
        MatchType::StartsWith
    }
    fn send_typing(&self) -> bool {
        false
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        let Some(message) = &ctx.message else { return };
        let url = args.first().cloned().unwrap_or_default();
        // SoundCloud のユーザーページ (曲ではないもの) には反応しない
        if url.starts_with("https://soundcloud.com/") && !url.contains('-') && url.split('/').count() <= 4 {
            return;
        }
        // "download" という名前の絵文字があればそれを、なければサーバーの最初の絵文字を使う
        let emoji = ctx.sctx.cache.guild(ctx.guild_id).and_then(|g| {
            let mut emojis: Vec<&Emoji> = g.emojis.values().collect();
            emojis.sort_by_key(|e| e.id);
            emojis.iter().rev().find(|e| e.name == "download").or_else(|| emojis.first()).map(|e| (e.id, e.name.clone(), e.animated))
        });
        let Some((id, name, animated)) = emoji else { return };
        if message.react(ctx.http(), ReactionType::Custom { animated, id, name: Some(name.clone()) }).await.is_err() {
            return;
        }
        ctx.app.reaction_messages.lock().push(ReactionMessage { message_id: message.id, channel_id: message.channel_id, content: message.content.clone(), emoji_name: name });
    }
}
