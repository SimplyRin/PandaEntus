use crate::classes::base_command::{Command, MatchType};
use crate::classes::panda_message_event::Ctx;
use async_trait::async_trait;
use serenity::all::*;

pub struct Outen;

#[async_trait]
impl Command for Outen {
    fn command(&self) -> &'static str {
        "横転"
    }
    fn aliases(&self) -> &'static [&'static str] {
        &["!outen"]
    }
    fn description(&self) -> Option<&'static str> {
        Some("おうてん")
    }
    fn match_type(&self) -> MatchType {
        MatchType::Contains
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("outen").description("おうてん"))
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        use rand::Rng;
        let max = ctx.app.data.get_i64("OutenMaster", 3).max(1);
        let random = rand::rng().random_range(1..=max);
        ctx.say(format!("https://api.rin.pink/pandaentus/{random}.jpg")).await;
    }
}
