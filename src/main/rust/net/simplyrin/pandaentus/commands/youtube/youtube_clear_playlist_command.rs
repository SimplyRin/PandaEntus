use crate::classes::base_command::{Command, Group};
use crate::classes::panda_message_event::Ctx;
use crate::utils::util::colors;
use async_trait::async_trait;
use super::*;

pub struct ClearPlaylist;

#[async_trait]
impl Command for ClearPlaylist {
    fn command(&self) -> &'static str {
        "!clearplaylist"
    }
    fn aliases(&self) -> &'static [&'static str] {
        &["!cp"]
    }
    fn description(&self) -> Option<&'static str> {
        Some("プレイリストを削除")
    }
    fn group(&self) -> Group {
        Group::Youtube
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("clearplaylist").description("プレイリストを削除"))
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        ctx.app.music.clear_queue(ctx.guild_id).await;
        ctx.say_embed(CreateEmbed::new().colour(color(colors::GREEN)).description("プレイリストを削除しました。")).await;
    }
}
