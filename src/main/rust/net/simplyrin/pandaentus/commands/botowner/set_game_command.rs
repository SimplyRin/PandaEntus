use crate::classes::base_command::{Command, Permission};
use crate::classes::panda_message_event::Ctx;
use crate::utils::util::colors;
use async_trait::async_trait;
use super::*;

pub struct SetGame;

#[async_trait]
impl Command for SetGame {
    fn command(&self) -> &'static str {
        "!setgame"
    }
    fn permission(&self) -> Permission {
        Permission::BotOwner
    }
    fn dm(&self) -> bool {
        true
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        if args.len() > 1 {
            let game = args[1..].join(" ").trim().to_string();
            if game.eq_ignore_ascii_case("reset") {
                ctx.sctx.set_presence(None, OnlineStatus::Online);
                ctx.say_embed(embed(colors::RED, "Reset")).await;
                return;
            }
            ctx.sctx.set_presence(Some(ActivityData::playing(game.clone())), OnlineStatus::Online);
            ctx.say_embed(embed(colors::GREEN, format!("Playing game has been set to '{game}'!"))).await;
            return;
        }
        ctx.say_embed(embed(colors::RED, "Usage: !setgame <game>")).await;
    }
}
