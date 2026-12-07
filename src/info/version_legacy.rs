use crate::command::Command;
use crate::ctx::Ctx;
use crate::util::colors;
use async_trait::async_trait;
use super::*;

pub struct VersionLegacy;

#[async_trait]
impl Command for VersionLegacy {
    fn command(&self) -> &'static str {
        "!version_legacy"
    }
    fn description(&self) -> Option<&'static str> {
        Some("PandaEntus のバージョンを確認")
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        let embed = CreateEmbed::new().colour(Colour::new(colors::GREEN)).field("Version:", crate::version::BUILD_TIME, true).field("Server uptime", system_uptime_text(), true);
        ctx.say_embed(embed).await;
    }
}
