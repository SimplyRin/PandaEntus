use crate::classes::base_command::{Command, Permission};
use crate::classes::panda_message_event::Ctx;
use async_trait::async_trait;
use super::*;

pub struct VoiceTextChannel;

#[async_trait]
impl Command for VoiceTextChannel {
    fn command(&self) -> &'static str {
        "!voicetextchannel"
    }
    fn aliases(&self) -> &'static [&'static str] {
        &["!vtc"]
    }
    fn permission(&self) -> Permission {
        Permission::ServerAdministrator
    }
    fn description(&self) -> Option<&'static str> {
        Some("通話者用テキストチャンネルの有効・無効を切り替えます")
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("voicetextchannel").description("通話者用テキストチャンネルの有効・無効を切り替えます").default_member_permissions(Permissions::MANAGE_GUILD))
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        let value = toggle(ctx, &format!("Server.{}.EnableVoiceTextChannel", ctx.guild_id.get()));
        ctx.say(format!("通話者用通話チャンネルを **{}** にしました。", if value { "無効" } else { "有効" })).await;
    }
}
