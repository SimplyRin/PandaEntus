use crate::classes::base_command::Command;
use crate::classes::panda_message_event::Ctx;
use crate::utils::util::{self, colors};
use async_trait::async_trait;
use super::*;
use crate::classes::panda_message_event::arg_or_slash;

pub struct Profile;

#[async_trait]
impl Command for Profile {
    fn command(&self) -> &'static str {
        "!profile"
    }
    fn description(&self) -> Option<&'static str> {
        Some("あなたのアカウント作成日を表示")
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("profile").description("あなたのアカウント作成日を表示").add_option(CreateCommandOption::new(CommandOptionType::User, "ユーザー", "指定したユーザーのアカウント作成日を確認").required(false)))
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        let arguments = arg_or_slash(ctx, args, "ユーザー", "!profile");
        let mut target = ctx.user.id;
        if arguments.len() > 1 {
            // 数値以外の ID など、取得できなかった場合は実行者自身の情報を表示する
            if let Some(id) = util::parse_user_id(&arguments[1]) {
                if let Some(id) = crate::utils::util::user_id(id) {
                    if ctx.sctx.cache.guild(ctx.guild_id).map(|g| g.members.contains_key(&id)).unwrap_or(false) {
                        target = id;
                    }
                }
            }
        }
        let info = ctx.sctx.cache.guild(ctx.guild_id).and_then(|g| g.members.get(&target).map(|m| (m.display_name().to_string(), m.user.id.created_at())));
        let (name, created) = info.unwrap_or_else(|| (ctx.member_name.clone(), ctx.user.id.created_at()));
        let embed = CreateEmbed::new().colour(Colour::new(colors::ORANGE)).field("アカウント名", name, false).field("アカウント作成日", date_text(created), false);
        ctx.say_embed(embed).await;
    }
}
