use crate::classes::base_command::{Command, Permission};
use crate::classes::panda_message_event::{slash_args, Ctx};
use async_trait::async_trait;
use serenity::all::*;

pub struct DefaultChannelName;

#[async_trait]
impl Command for DefaultChannelName {
    fn command(&self) -> &'static str {
        "!defaultchannelname"
    }
    fn aliases(&self) -> &'static [&'static str] {
        &["!dcn"]
    }
    fn permission(&self) -> Permission {
        Permission::ServerAdministrator
    }
    fn description(&self) -> Option<&'static str> {
        Some("ボイスチャンネルのデフォルト名を設定・削除します")
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(
            CreateCommand::new("defaultchannelname")
                .description("ボイスチャンネルのデフォルト名を設定・削除します")
                .default_member_permissions(Permissions::MANAGE_GUILD)
                .add_option(CreateCommandOption::new(CommandOptionType::String, "操作", "設定または削除").required(true).add_string_choice("設定", "set").add_string_choice("削除", "delete"))
                .add_option(CreateCommandOption::new(CommandOptionType::Channel, "チャンネル", "対象のボイスチャンネル").required(true).channel_types(vec![ChannelType::Voice]))
                .add_option(CreateCommandOption::new(CommandOptionType::String, "名前", "デフォルトのチャンネル名 (設定のとき)").required(false)),
        )
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        let args = &slash_args(ctx, args, &["操作", "チャンネル", "名前"]);
        let name = self.command();
        if args.len() > 1 {
            if args[1].eq_ignore_ascii_case("set") {
                if args.len() > 3 {
                    let channel_name = &args[2];
                    let default_name = args[3..].join(" ").trim().to_string();
                    ctx.app.data.set(&format!("DefaultChannelName.{channel_name}.Default"), default_name.clone());
                    ctx.app.data.save_if_dirty();
                    ctx.say(format!("{channel_name} -> \"{default_name}\"")).await;
                    return;
                }
                ctx.say(format!("使用方法: {name} set <チャンネルID> <デフォルトチャンネル名>")).await;
                return;
            }
            if args[1].eq_ignore_ascii_case("delete") {
                if args.len() > 2 {
                    ctx.app.data.remove(&format!("DefaultChannelName.{}.Default", args[2]));
                    ctx.app.data.save_if_dirty();
                    ctx.say(format!("削除しました: {}", args[2])).await;
                    return;
                }
                ctx.say(format!("使用方法: {name} delete <チャンネルID>")).await;
                return;
            }
        }
        ctx.say(format!("使用方法: {name} <set|delete> <チャンネルID> <チャンネル名>")).await;
    }
}
