use crate::classes::base_command::{Command, Group};
use crate::classes::panda_message_event::Ctx;
use crate::utils::util::colors;
use async_trait::async_trait;
use super::*;

pub struct Help;

impl Help {
    pub(super) fn embed(&self, ctx: &Ctx) -> CreateEmbed {
        let mut embed = CreateEmbed::new().author(CreateEmbedAuthor::new("🎵 Music Bot 機能コマンド一覧 / ヘルプ")).colour(color(colors::CYAN));
        for command in ctx.app.command_names(Group::Youtube) {
            let Some(description) = command.description() else { continue };
            let aliases = command.aliases();
            let name = if aliases.is_empty() { command.command().to_string() } else { format!("{} ({})", command.command(), aliases.join(", ")) };
            embed = embed.field(name, description, true);
        }
        embed
    }
}

#[async_trait]
impl Command for Help {
    fn command(&self) -> &'static str {
        "!ythelp"
    }
    fn aliases(&self) -> &'static [&'static str] {
        &["!youtube"]
    }
    fn description(&self) -> Option<&'static str> {
        Some("Music Bot のヘルプを表示")
    }
    fn group(&self) -> Group {
        Group::Youtube
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("ythelp").description("Music Bot のヘルプを表示"))
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        ctx.say_embed(self.embed(ctx)).await;
    }
}
