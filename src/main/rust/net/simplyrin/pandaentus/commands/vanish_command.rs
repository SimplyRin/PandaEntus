use crate::classes::base_command::Command;
use crate::classes::panda_message_event::Ctx;
use crate::utils::util::{self, colors};
use async_trait::async_trait;
use super::*;

pub struct Vanish;

#[async_trait]
impl Command for Vanish {
    fn command(&self) -> &'static str {
        "!vanish"
    }
    fn description(&self) -> Option<&'static str> {
        Some("通話ログ一覧から自分を表示しないように")
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("vanish").description("通話ログ一覧から自分を表示しないように"))
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        let mut user = ctx.user.id;
        // Bot オーナーは他のユーザーを指定できる
        if args.len() > 1 && ctx.app.is_bot_owner(ctx.user.id) {
            if let Some(id) = util::parse_user_id(&args[1]).and_then(crate::utils::util::user_id) {
                if ctx.sctx.cache.guild(ctx.guild_id).map(|g| g.members.contains_key(&id)).unwrap_or(false) {
                    user = id;
                }
            }
        }
        let path = format!("User.{}.{}.Vanish", user.get(), ctx.guild_id.get());
        let value = !ctx.app.data.get_bool(&path, false);
        ctx.app.data.set(&path, value);
        let embed = CreateEmbed::new().colour(Colour::new(colors::GRAY)).description(format!("通話ログ表示: {}.", if value { "オフ" } else { "オン" }));
        ctx.say_embed(embed).await;
    }
}
