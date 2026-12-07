//! 画像・動画・音声を扱うコマンド (textgen / OCR / TikTok / Instagram / hv / kv)。

use crate::command::{Command, MatchType};
use crate::ctx::Ctx;
use crate::music::TTS_FOLDER;
use crate::util::{self, colors, BOT_USER_AGENT};
use async_trait::async_trait;
use serenity::all::*;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

pub fn commands() -> Vec<Arc<dyn Command>> {
    vec![Arc::new(TextGen), Arc::new(Ocr), Arc::new(TikTok), Arc::new(InstaReel), Arc::new(Hv), Arc::new(Kv), Arc::new(Ps)]
}

fn usage(args: &[String], rest: &str) -> String {
    format!("使用方法: {} {rest}", args.first().cloned().unwrap_or_default())
}

/// Discord に添付できるファイルの大きさの上限 (ブーストレベルによる)
fn max_file_size(ctx: &Ctx) -> u64 {
    const MB: u64 = 1024 * 1024;
    match ctx.sctx.cache.guild(ctx.guild_id).map(|g| g.premium_tier) {
        Some(PremiumTier::Tier2) => 50 * MB,
        Some(PremiumTier::Tier3) => 100 * MB,
        _ => 10 * MB,
    }
}

struct TextGen;

#[async_trait]
impl Command for TextGen {
    fn command(&self) -> &'static str {
        "!textgen"
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        if args.len() <= 1 {
            ctx.say_embed(CreateEmbed::new().colour(Colour::new(colors::RED)).description(usage(args, "<テキスト>"))).await;
            return;
        }
        let text = urlencoding::encode(&args[1]).into_owned();
        let body = format!("LogoID=39&Text={text}&FontSize=70&Color1_color=23320000&Integer5=3&Integer7=0&Integer8=0&Integer14_color=#23000000^&Integer6=95&Integer9=0&Integer13=on&Integer12=on&FileFormat=6&BackgroundColor_color=#23FFFFFF");
        let response = ctx
            .app
            .http_client
            .post("https://ja.cooltext.com/PostChange")
            .header("origin", "https://ja.cooltext.com")
            .header("accept-language", "ja-JP,ja;q=0.9,en;q=0.8,zh-CN;q=0.7,zh;q=0.6")
            .header("user-agent", BOT_USER_AGENT)
            .header("content-type", "application/x-www-form-urlencoded; charset=UTF-8")
            .header("accept", "*/*")
            .header("referer", "https://ja.cooltext.com/Logo-Design-Particle")
            .header("x-requested-with", "XMLHttpRequest")
            .timeout(Duration::from_secs(30))
            .body(body)
            .send()
            .await;
        let location = match response {
            Ok(r) => r.json::<serde_json::Value>().await.ok().and_then(|v| v.get("renderLocation").and_then(|l| l.as_str().map(String::from))),
            Err(e) => {
                tracing::warn!("[TextGen] {e}");
                None
            }
        };
        match location {
            Some(url) => {
                ctx.say_embed(CreateEmbed::new().colour(Colour::new(colors::GREEN)).description("Image generated!").image(url)).await;
            }
            None => {
                ctx.say_embed(CreateEmbed::new().colour(Colour::new(colors::RED)).description("画像の生成に失敗しました。")).await;
            }
        }
    }
}

struct Ocr;

#[async_trait]
impl Command for Ocr {
    fn command(&self) -> &'static str {
        "!ocr"
    }
    fn description(&self) -> Option<&'static str> {
        Some("画像から文字を解析")
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("ocr").description("画像から文字を解析").add_option(CreateCommandOption::new(CommandOptionType::String, "言語", "jpn, eng").required(false)))
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        let requested = if ctx.is_slash() { ctx.slash_option("言語") } else { args.get(1).cloned() };
        let language = requested.map(|s| s.to_lowercase()).filter(|s| s == "jpn" || s == "eng").unwrap_or_else(|| "jpn".into());
        let attachments = ctx.message.as_ref().map(|m| m.attachments.clone()).unwrap_or_default();
        if attachments.is_empty() {
            ctx.say("画像ファイルを付けてもう一度実行してください。").await;
            return;
        }
        for attachment in attachments {
            let extension = attachment.filename.rsplit_once('.').map(|(_, e)| e.to_lowercase());
            let Some(extension) = extension.filter(|e| e == "jpg" || e == "png" || e == "jpeg") else {
                ctx.say(".JPG, .PNG のみ対応しています。").await;
                continue;
            };
            let folder = PathBuf::from("ocr");
            let _ = std::fs::create_dir_all(&folder);
            let file = folder.join(format!("{}.{extension}", util::short_id()));
            let result = ocr_one(ctx, &attachment.url, &file, &language).await;
            let _ = std::fs::remove_file(&file);
            match result {
                Ok(text) => {
                    ctx.say(format!("```{text}```")).await;
                }
                Err(OcrError::Unavailable) => {
                    ctx.say("このサーバーでは OCR を使用できません。(tesseract がインストールされていません)").await;
                }
                Err(OcrError::Failed) => {
                    ctx.say("解析に失敗しました。").await;
                }
            }
        }
    }
}

enum OcrError {
    Unavailable,
    Failed,
}

async fn ocr_one(ctx: &Ctx, url: &str, file: &PathBuf, language: &str) -> Result<String, OcrError> {
    let bytes = async {
        let r = ctx.app.http_client.get(url).header("user-agent", BOT_USER_AGENT).timeout(Duration::from_secs(30)).send().await.ok()?;
        r.error_for_status().ok()?.bytes().await.ok()
    }
    .await
    .ok_or(OcrError::Failed)?;
    std::fs::write(file, &bytes).map_err(|_| OcrError::Failed)?;
    let tesseract = util::find_on_path("tesseract").ok_or(OcrError::Unavailable)?;
    let mut command = vec![tesseract.to_string_lossy().into_owned(), file.to_string_lossy().into_owned(), "stdout".into(), "-l".into(), language.into()];
    let tessdata = PathBuf::from("tessdata");
    if tessdata.is_dir() {
        command.push("--tessdata-dir".into());
        command.push(tessdata.canonicalize().unwrap_or(tessdata).to_string_lossy().into_owned());
    }
    let result = util::run_process(&command, Duration::from_secs(120)).await.ok_or(OcrError::Unavailable)?;
    if !result.success() {
        tracing::warn!("[OCR] {}", result.describe_failure());
        return Err(OcrError::Failed);
    }
    Ok(result.stdout.join("\n").trim_end().to_string())
}

struct TikTok;

#[async_trait]
impl Command for TikTok {
    fn command(&self) -> &'static str {
        "https://vt.tiktok.com/"
    }
    fn match_type(&self) -> MatchType {
        MatchType::StartsWith
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        let Some(url) = args.first().and_then(|a| util::safe_url(a, "tiktok.com")) else { return };
        let id = util::short_id();
        let folder = PathBuf::from("tiktok");
        let _ = std::fs::create_dir_all(&folder);
        tracing::info!("[TikTok] [{id}] Downloading: {url}");
        let output = folder.join(format!("{id}.%(ext)s"));
        // Discord でそのまま再生できるように、H.264 の動画を優先する
        let result = ctx.app.tools.run_yt_dlp(&["-S".into(), "vcodec:h264".into(), "--output".into(), std::path::absolute(&output).unwrap_or(output).to_string_lossy().into_owned(), "--".into(), url], Duration::from_secs(300)).await;
        let downloaded = find_downloaded(&folder, &id);
        let outcome = self.send(ctx, &id, result.as_ref().map(|r| r.success()).unwrap_or(false), downloaded.as_ref(), result.as_ref().map(|r| r.describe_failure())).await;
        let _ = outcome;
        // 途中で止まったときの .part なども含めて片付ける
        if let Ok(entries) = std::fs::read_dir(&folder) {
            for e in entries.flatten() {
                if e.file_name().to_string_lossy().starts_with(&format!("{id}.")) {
                    let _ = std::fs::remove_file(e.path());
                }
            }
        }
    }
}

impl TikTok {
    async fn send(&self, ctx: &Ctx, id: &str, success: bool, downloaded: Option<&PathBuf>, failure: Option<String>) {
        let Some(downloaded) = downloaded.filter(|_| success) else {
            tracing::warn!("[TikTok] [{id}] ダウンロードに失敗しました: {}", failure.unwrap_or_else(|| "yt-dlp を使用できません".into()));
            ctx.say("TikTok の動画を取得できませんでした。").await;
            return;
        };
        let size = std::fs::metadata(downloaded).map(|m| m.len()).unwrap_or(0);
        if size > max_file_size(ctx) {
            ctx.say(format!("動画が大きすぎるため、送信できませんでした。({})", util::format_size(size as f64))).await;
            return;
        }
        // tiktok チャンネルがあればそちらへ、なければ実行したチャンネルへ送信する
        let tiktok = ctx.sctx.cache.guild(ctx.guild_id).and_then(|g| crate::guildx::text_channels_by_name(&g, "tiktok").first().copied());
        let channel = tiktok.unwrap_or(ctx.channel_id);
        tracing::info!("[TikTok] [{id}] Sending to {}", channel.get());
        let extension = downloaded.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
        let attachment = match CreateAttachment::path(downloaded).await {
            Ok(mut a) => {
                a.filename = format!("tiktok-{id}.{extension}");
                a
            }
            Err(e) => {
                tracing::warn!("[TikTok] [{id}] {e}");
                return;
            }
        };
        let mut message = CreateMessage::new().add_file(attachment);
        if tiktok.is_some() {
            message = message.content(format!("<@{}>", ctx.user.id.get()));
        }
        if let Err(e) = channel.send_message(ctx.http(), message).await {
            tracing::warn!("[TikTok] [{id}] 送信できませんでした: {e}");
        }
    }
}

fn find_downloaded(folder: &PathBuf, id: &str) -> Option<PathBuf> {
    std::fs::read_dir(folder).ok()?.flatten().map(|e| e.path()).find(|p| p.is_file() && p.file_name().map(|n| n.to_string_lossy().starts_with(&format!("{id}.")) && !n.to_string_lossy().ends_with(".part")).unwrap_or(false))
}

struct InstaReel;

#[async_trait]
impl Command for InstaReel {
    fn command(&self) -> &'static str {
        "https://www.instagram.com/reel/"
    }
    fn match_type(&self) -> MatchType {
        MatchType::StartsWith
    }
    fn send_typing(&self) -> bool {
        false
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        let Some(first) = args.first() else { return };
        let Some(url) = util::safe_url(first.split('?').next().unwrap_or(""), "instagram.com") else { return };
        let id = util::short_id();
        tracing::info!("[InstaReel] [{id}] Checking: {url}");
        let result = ctx.app.tools.run_yt_dlp(&["--get-url".into(), "--".into(), url], Duration::from_secs(120)).await;
        let Some(result) = result.filter(|r| r.success()) else {
            tracing::warn!("[InstaReel] [{id}] 取得に失敗しました");
            return;
        };
        for line in result.stdout {
            tracing::info!("[InstaReel] [{id}] {line}");
            if line.to_lowercase().starts_with("https://") {
                ctx.say(line.trim().to_string()).await;
            }
        }
    }
}

struct Hv;

#[async_trait]
impl Command for Hv {
    fn command(&self) -> &'static str {
        "!hv"
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        let app = &ctx.app;
        let Some(voice_channel) = ctx.voice_channel() else {
            ctx.error_embed("ボイスチャンネルに接続してください！").await;
            return;
        };
        if args.len() <= 1 {
            ctx.error_embed(format!("使用方法: {} <ボイス> ({} 文字まで、1 日 {} 回まで)", args.first().cloned().unwrap_or_default(), crate::coefont::MAX_LENGTH, crate::coefont::DAILY_LIMIT)).await;
            return;
        }
        let text = args[1..].join(" ").trim().to_string();
        let length = text.chars().count();
        if length > crate::coefont::MAX_LENGTH {
            ctx.error_embed(format!("{} 文字までです。({length} 文字)", crate::coefont::MAX_LENGTH)).await;
            return;
        }
        if let Some(connected) = app.bot_voice_channel(ctx.guild_id) {
            if connected != voice_channel {
                ctx.error_embed(format!("Bot は別のボイスチャンネル ({}) に参加しています。", ctx.voice_channel_name(connected))).await;
                return;
            }
        }
        if !app.coefont.try_acquire() {
            ctx.error_embed(format!("今日の使用回数 ({} 回) に達しました。日本時間の 0 時にリセットされます。", crate::coefont::DAILY_LIMIT)).await;
            return;
        }
        let message = ctx.say(format!("🎤 音声を生成しています... (今日の残り {} 回)", app.coefont.remaining())).await;
        let _ = std::fs::create_dir_all(TTS_FOLDER);
        let file = PathBuf::from(TTS_FOLDER).join(format!("hv-{}.wav", uuid::Uuid::new_v4()));
        if let Err(e) = app.coefont.generate(&text, &file).await {
            // 生成できなかったときは、使用回数を戻す
            let _ = std::fs::remove_file(&file);
            app.coefont.release();
            tracing::warn!("[CoeFont] {e}");
            if let Some(mut m) = message {
                let _ = m.edit(ctx.http(), EditMessage::new().content(format!("❌ {e}"))).await;
            }
            return;
        }
        app.tts.connect(app, ctx.guild_id, voice_channel).await;
        app.tts.enqueue_file(app, ctx.guild_id, file).await;
        if let Some(mut m) = message {
            let _ = m.edit(ctx.http(), EditMessage::new().content(format!("🎤 再生します。(今日の残り {} 回)", app.coefont.remaining()))).await;
        }
    }
}

struct Kv;

#[async_trait]
impl Command for Kv {
    fn command(&self) -> &'static str {
        "!kv"
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        let app = &ctx.app;
        let Some(voice_channel) = ctx.voice_channel() else {
            ctx.error_embed("ボイスチャンネルに接続してください！").await;
            return;
        };
        if args.len() <= 1 {
            ctx.error_embed(usage(args, "<ボイス>")).await;
            return;
        }
        let value = args[1..].join(" ").trim().to_string();
        if let Some(m) = &ctx.message {
            let _ = m.delete(ctx.http()).await;
        }
        let _ = std::fs::create_dir_all(TTS_FOLDER);
        let file = PathBuf::from(TTS_FOLDER).join(format!("kv-{}.wav", util::short_id()));
        let key = app.config.get_string_or("VoiceTextApiKey", "");
        if generate_voicetext(ctx, &key, &value, &file).await {
            app.tts.connect(app, ctx.guild_id, voice_channel).await;
            app.tts.enqueue_file(app, ctx.guild_id, file).await;
        } else {
            let _ = std::fs::remove_file(&file);
            ctx.say("音声を生成できませんでした。").await;
        }
    }
}

/// VoiceText Web API で text を読み上げた音声 (wav) を output に保存する。成功したら true を返す。
async fn generate_voicetext(ctx: &Ctx, api_key: &str, text: &str, output: &PathBuf) -> bool {
    let form = [("text", text), ("speaker", "show"), ("pitch", "150"), ("format", "wav")];
    let response = ctx.app.http_client.post("https://api.voicetext.jp/v1/tts").basic_auth(api_key, Some("")).form(&form).timeout(Duration::from_secs(30)).send().await;
    let response = match response {
        Ok(r) => r,
        Err(e) => {
            tracing::warn!("[VoiceText] 生成に失敗しました: {e}");
            return false;
        }
    };
    if !response.status().is_success() {
        tracing::warn!("[VoiceText] 生成に失敗しました: HTTP {}", response.status().as_u16());
        return false;
    }
    match response.bytes().await {
        Ok(bytes) => std::fs::write(output, bytes).is_ok(),
        Err(_) => false,
    }
}

struct Ps;

#[async_trait]
impl Command for Ps {
    fn command(&self) -> &'static str {
        "!ps"
    }
    fn description(&self) -> Option<&'static str> {
        Some("このチャンネルの発言を読み上げます (もう一度実行すると停止)")
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("ps").description("このチャンネルの発言を読み上げます (もう一度実行すると停止)"))
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        let app = &ctx.app;
        let manager = &app.tts;
        let session = manager.get_session(ctx.guild_id);
        // このチャンネルを読み上げ中なら停止する
        if let Some(s) = &session {
            if s.text_channel == ctx.channel_id {
                manager.stop(app, ctx.guild_id).await;
                ctx.say("🔇 読み上げを停止しました。").await;
                return;
            }
        }
        if !manager.open_jtalk.is_ready().await {
            ctx.say("Open JTalk を使用できません。サーバーに open_jtalk、辞書、音声モデル (.htsvoice) を導入して、config.yml の OpenJTalk を設定してください。").await;
            return;
        }
        let Some(voice_channel) = ctx.voice_channel() else {
            ctx.say("ボイスチャンネルに接続してから実行してください。").await;
            return;
        };
        if let Some(connected) = app.bot_voice_channel(ctx.guild_id) {
            if connected != voice_channel {
                ctx.say(format!("Bot は別のボイスチャンネル ({}) に参加しています。", ctx.voice_channel_name(connected))).await;
                return;
            }
        }
        manager.start(app, ctx.guild_id, ctx.channel_id, voice_channel).await;
        let mention = format!("<#{}>", ctx.channel_id.get());
        let mut message = if session.is_some() { format!("🔊 読み上げるチャンネルを {mention} に変更しました。") } else { format!("🔊 {mention} の発言を読み上げます。(!ps でもう一度実行すると停止)") };
        message += "\n先頭に `;` を付けた発言は読み上げません。";
        if let Some(voice) = crate::tts::voice::TtsVoice::for_user(ctx.user.id.get(), manager.open_jtalk.voices()) {
            message += &format!("\nあなたの声: {}", voice.describe());
        }
        ctx.say(message).await;
    }
}
