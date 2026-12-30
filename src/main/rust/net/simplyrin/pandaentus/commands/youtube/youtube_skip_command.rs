use crate::classes::base_command::{Command, Group};
use crate::classes::panda_message_event::Ctx;
use async_trait::async_trait;
use super::*;

pub struct Skip;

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
