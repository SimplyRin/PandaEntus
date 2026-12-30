use crate::classes::base_command::{Command, Group};
use crate::classes::panda_message_event::Ctx;
use crate::audio::{update_voice_status, TrackStatus};
use async_trait::async_trait;
use super::*;

pub struct Stop;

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
