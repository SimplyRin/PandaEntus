use crate::classes::base_command::Command;
use crate::classes::panda_message_event::Ctx;
use async_trait::async_trait;
use serenity::all::*;

pub struct Ps;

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
        message += "\n先頭に `;` を付けた発言は読み上げません。読み方は !dict で登録できます。";
        if let Some(voice) = tts_rs::TtsVoice::for_user(ctx.user.id.get(), manager.open_jtalk.voices()) {
            message += &format!("\nあなたの声: {}", voice.describe());
        }
        ctx.say(message).await;
    }
}
