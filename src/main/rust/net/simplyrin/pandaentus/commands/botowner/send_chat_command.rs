use crate::classes::base_command::{Command, Permission};
use crate::classes::panda_message_event::Ctx;
use crate::utils::util::colors;
use async_trait::async_trait;
use super::*;

pub struct SendChat;

#[async_trait]
impl Command for SendChat {
    fn command(&self) -> &'static str {
        "!sendchat"
    }
    fn permission(&self) -> Permission {
        Permission::BotOwner
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        if args.len() > 2 {
            let target = args[1].parse::<u64>().ok().and_then(crate::utils::util::channel_id).filter(|id| {
                let cache = &ctx.sctx.cache;
                cache.guilds().into_iter().any(|g| cache.guild(g).map(|g| g.channels.get(id).map(|ch| ch.kind == ChannelType::Text).unwrap_or(false)).unwrap_or(false))
            });
            let Some(target) = target else {
                ctx.say_embed(embed(colors::RED, "チャンネルが見つかりませんでした。")).await;
                return;
            };
            let message = args[2..].join(" ").trim().to_string();
            if let Err(e) = target.say(ctx.http(), message).await {
                tracing::warn!("[SendChat] {e}");
                ctx.say_embed(embed(colors::RED, format!("送信できませんでした: {e}"))).await;
            }
            return;
        }
        ctx.say_embed(embed(colors::RED, "Usage: !sendchat <channelId> <message>")).await;
    }
}
