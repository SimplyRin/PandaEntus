use crate::command::{Command, Permission};
use crate::ctx::Ctx;
use async_trait::async_trait;
use super::*;

pub struct VoiceTimeLog;

#[async_trait]
impl Command for VoiceTimeLog {
    fn command(&self) -> &'static str {
        "!voicetimelog"
    }
    fn permission(&self) -> Permission {
        Permission::ServerAdministrator
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        let value = toggle(ctx, &format!("Server.{}.NoSendLogTimeLog", ctx.guild_id.get()));
        ctx.say(format!("通話ログ表示を **{}** にしました。", if value { "無効" } else { "有効" })).await;
    }
}
