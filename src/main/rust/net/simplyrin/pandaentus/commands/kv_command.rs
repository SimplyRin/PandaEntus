use crate::classes::base_command::Command;
use crate::classes::panda_message_event::Ctx;
use crate::audio::TTS_FOLDER;
use crate::utils::util::{self};
use async_trait::async_trait;
use std::path::PathBuf;
use std::time::Duration;
use crate::classes::panda_message_event::{slash_args, usage};
use serenity::all::*;

pub struct Kv;

#[async_trait]
impl Command for Kv {
    fn command(&self) -> &'static str {
        "!kv"
    }
    fn description(&self) -> Option<&'static str> {
        Some("通話でテキストを読み上げます (VoiceText)")
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("kv").description("通話でテキストを読み上げます (VoiceText)").add_option(CreateCommandOption::new(CommandOptionType::String, "テキスト", "読み上げるテキスト").required(true)))
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        let args = &slash_args(ctx, args, &["テキスト"]);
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
