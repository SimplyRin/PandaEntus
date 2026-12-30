use crate::classes::base_command::{Command, Group};
use crate::classes::panda_message_event::Ctx;
use crate::audio::{update_voice_status, TrackStatus};
use async_trait::async_trait;
use super::*;

pub struct Disconnect;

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
