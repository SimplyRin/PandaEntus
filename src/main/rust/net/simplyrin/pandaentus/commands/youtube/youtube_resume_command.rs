use crate::classes::base_command::{Command, Group};
use crate::classes::panda_message_event::Ctx;
use async_trait::async_trait;
use super::*;

pub struct Resume;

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
