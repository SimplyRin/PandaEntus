use crate::classes::base_command::Command;
use crate::classes::panda_message_event::Ctx;
use async_trait::async_trait;
use serenity::all::*;

pub struct Same;

#[async_trait]
impl Command for Same {
    fn command(&self) -> &'static str {
        "!same"
    }
    fn description(&self) -> Option<&'static str> {
        Some("驚かせましょう！")
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("same").description("驚かせましょう！"))
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        ctx.say("https://api.rin.pink/pandaentus/same.jpg").await;
    }
}
