use crate::classes::base_command::{Command, Permission};
use crate::classes::panda_message_event::Ctx;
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
    fn description(&self) -> Option<&'static str> {
        Some("通話チャンネル管理機能の有効・無効を切り替えます")
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("channelmanagement").description("通話チャンネル管理機能の有効・無効を切り替えます").default_member_permissions(Permissions::MANAGE_GUILD))
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        let disabled = toggle(ctx, &format!("Server.{}.DisableChannelManagement", ctx.guild_id.get()));
        ctx.say(format!("通話チャンネル管理機能を **{}** にしました。", if disabled { "無効" } else { "有効" })).await;
    }
}
