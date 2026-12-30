use crate::classes::base_command::{Command, Group};
use crate::classes::panda_message_event::Ctx;
use async_trait::async_trait;
use super::*;

pub struct Shuffle;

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
