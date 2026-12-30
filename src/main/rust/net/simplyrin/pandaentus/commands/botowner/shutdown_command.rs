use crate::classes::base_command::{Command, Permission};
use crate::classes::panda_message_event::Ctx;
use async_trait::async_trait;

pub struct Shutdown;

#[async_trait]
impl Command for Shutdown {
    fn command(&self) -> &'static str {
        "!shutdown"
    }
    fn permission(&self) -> Permission {
        Permission::BotOwner
    }
    fn dm(&self) -> bool {
        true
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        ctx.say(":wave:").await;
        // 意図した停止なので、再起動しない終了コードにする (systemd の RestartPreventExitStatus)
        ctx.app.stop();
    }
}
