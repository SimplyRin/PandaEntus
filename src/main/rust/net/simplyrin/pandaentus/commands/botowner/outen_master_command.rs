use crate::classes::base_command::{Command, Permission};
use crate::classes::panda_message_event::Ctx;
use async_trait::async_trait;

pub struct OutenMaster;

#[async_trait]
impl Command for OutenMaster {
    fn command(&self) -> &'static str {
        "!outenmaster"
    }
    fn description(&self) -> Option<&'static str> {
        Some("これであなたも横転マスター！")
    }
    fn permission(&self) -> Permission {
        Permission::BotOwner
    }
    fn dm(&self) -> bool {
        true
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        if let Some(i) = args.get(1).and_then(|s| s.parse::<i64>().ok()) {
            ctx.app.data.set("OutenMaster", i);
            ctx.app.data.save_if_dirty();
            ctx.say(format!("おうてんマスターの数を {i} に設定しました。")).await;
            return;
        }
        ctx.say("おうてんマスターの数を設定するには、`!outenmaster <数>` の形式でコマンドを実行してください。").await;
    }
}
