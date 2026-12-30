use crate::classes::base_command::{Command, Permission};
use crate::classes::panda_message_event::Ctx;
use async_trait::async_trait;

pub struct Restart;

#[async_trait]
impl Command for Restart {
    fn command(&self) -> &'static str {
        "!restart"
    }
    fn description(&self) -> Option<&'static str> {
        Some("Bot を再起動します。")
    }
    fn permission(&self) -> Permission {
        Permission::BotOwner
    }
    fn dm(&self) -> bool {
        true
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        let app = &ctx.app;
        if args.len() > 1 {
            if args[1].eq_ignore_ascii_case("now") {
                let name = crate::tools::restarter::script_name(&app.config);
                if crate::tools::restarter::start_script(&app.config).is_none() {
                    ctx.say(format!("再起動用のスクリプト ({name}) が見つかりません。config.yml の Bot.Restart-Script を確認してください。")).await;
                    return;
                }
                ctx.say("再起動しています...。").await;
                if !crate::tools::restarter::schedule_restart(&app.config) {
                    ctx.say("再起動の用意に失敗しました。").await;
                    return;
                }
                app.exit(0);
            }
            if args[1].eq_ignore_ascii_case("inactive") {
                ctx.say("この機能はまだ実装されていません。").await;
                return;
            }
        }
        ctx.say("使用方法: !restart <now|inactive>\n- now: Bot を今すぐ再起動します。\n- inactive: 通話が進行している場合、全ての通話が終了した時 Bot を再起動します。").await;
    }
}
