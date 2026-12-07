use crate::command::Command;
use crate::ctx::Ctx;
use async_trait::async_trait;
use serenity::all::*;

pub struct Yoshi;

#[async_trait]
impl Command for Yoshi {
    fn command(&self) -> &'static str {
        "!yoshi"
    }
    fn description(&self) -> Option<&'static str> {
        Some("ヨシ！")
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("yoshi").description("ヨシ！"))
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        ctx.say("https://api.rin.pink/pandaentus/yoshi.png").await;
    }
}
