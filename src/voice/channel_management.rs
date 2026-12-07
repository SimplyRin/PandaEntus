use crate::command::{Command, Permission};
use crate::ctx::Ctx;
use async_trait::async_trait;
use super::*;

pub struct ChannelManagement;

#[async_trait]
impl Command for ChannelManagement {
    fn command(&self) -> &'static str {
        "!channelmanagement"
    }
    fn permission(&self) -> Permission {
        Permission::ServerAdministrator
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        let disabled = toggle(ctx, &format!("Server.{}.DisableChannelManagement", ctx.guild_id.get()));
        ctx.say(format!("通話チャンネル管理機能を **{}** にしました。", if disabled { "無効" } else { "有効" })).await;
    }
}
