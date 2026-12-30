use crate::classes::base_command::Command;
use crate::classes::panda_message_event::Ctx;
use crate::utils::util::{self};
use async_trait::async_trait;
use super::*;
use crate::classes::panda_message_event::arg_or_slash;

pub struct Icon;

#[async_trait]
impl Command for Icon {
    fn command(&self) -> &'static str {
        "!icon"
    }
    fn description(&self) -> Option<&'static str> {
        Some("アカウントのアイコンを表示")
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("icon").description("アカウントのアイコンを表示").add_option(CreateCommandOption::new(CommandOptionType::User, "ユーザー", "指定したユーザーのアイコンを表示").required(true)))
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        let arguments = arg_or_slash(ctx, args, "ユーザー", "!icon");
        if arguments.len() > 1 {
            let url = util::parse_user_id(&arguments[1]).and_then(crate::utils::util::user_id).and_then(|id| ctx.sctx.cache.guild(ctx.guild_id).and_then(|g| g.members.get(&id).map(|m| m.user.face())));
            match url {
                Some(url) => ctx.say(url).await,
                None => ctx.say("ユーザーが見つかりませんでした。").await,
            };
            return;
        }
        ctx.say("使用方法: !icon <ユーザーID|メンション>").await;
    }
}
