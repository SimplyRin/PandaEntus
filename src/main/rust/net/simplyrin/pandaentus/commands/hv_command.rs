use crate::classes::base_command::Command;
use crate::classes::panda_message_event::{slash_args, Ctx};
use crate::audio::TTS_FOLDER;
use async_trait::async_trait;
use serenity::all::*;
use std::path::PathBuf;

pub struct Hv;

#[async_trait]
impl Command for Hv {
    fn command(&self) -> &'static str {
        "!hv"
    }
    fn description(&self) -> Option<&'static str> {
        Some("通話でテキストを読み上げます (CoeFont)")
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("hv").description("通話でテキストを読み上げます (CoeFont)").add_option(CreateCommandOption::new(CommandOptionType::String, "テキスト", "読み上げるテキスト").required(true)))
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        let args = &slash_args(ctx, args, &["テキスト"]);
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
