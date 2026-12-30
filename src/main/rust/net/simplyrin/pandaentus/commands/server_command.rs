use crate::classes::base_command::Command;
use crate::classes::panda_message_event::Ctx;
use crate::utils::util::colors;
use async_trait::async_trait;
use super::*;

pub struct Server;

#[async_trait]
impl Command for Server {
    fn command(&self) -> &'static str {
        "!server"
    }
    fn description(&self) -> Option<&'static str> {
        Some("サーバーの作成日を表示")
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("server").description("サーバーの作成日を表示"))
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        let embed = CreateEmbed::new().colour(Colour::new(colors::ORANGE)).field("サーバー作成日", date_text(ctx.guild_id.created_at()), true);
        ctx.say_embed(embed).await;
    }
}
