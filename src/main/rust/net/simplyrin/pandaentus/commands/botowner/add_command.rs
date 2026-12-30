use crate::classes::base_command::{Command, Permission};
use crate::classes::panda_message_event::Ctx;
use async_trait::async_trait;

pub struct Add;

#[async_trait]
impl Command for Add {
    fn command(&self) -> &'static str {
        "!add"
    }
    fn permission(&self) -> Permission {
        Permission::BotOwner
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        if args.len() > 3 {
            let base = format!("LocalMessage.{}", ctx.channel_id.get());
            ctx.app.data.set(&format!("{base}.Message"), args[1].clone());
            ctx.app.data.set(&format!("{base}.Value.1"), args[2].clone());
            ctx.app.data.set(&format!("{base}.Value.2"), args[3].clone());
            ctx.app.data.save_if_dirty();
            ctx.say("設定しました。").await;
            return;
        }
        ctx.say("使用方法: !add <メッセージ> <内容1> <内容2>").await;
    }
}
