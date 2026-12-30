use crate::classes::base_command::{Command, Group};
use crate::classes::panda_message_event::Ctx;
use async_trait::async_trait;
use super::*;

pub struct Pause;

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
