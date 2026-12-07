use crate::command::{Command, Permission};
use crate::ctx::Ctx;
use crate::guildx;
use crate::util::colors;
use async_trait::async_trait;
use super::*;

pub struct AddVc;

#[async_trait]
impl Command for AddVc {
    fn command(&self) -> &'static str {
        "!add-vc"
    }
    fn permission(&self) -> Permission {
        Permission::ServerAdministrator
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        let Some((category, existing)) = ctx.sctx.cache.guild(ctx.guild_id).and_then(|g| guildx::voice_category(&g).map(|c| (c, guildx::category_voice_channels(&g, c).len()))) else {
            ctx.say_embed(embed(colors::RED, "Voice Channels カテゴリが見つかりません。")).await;
            return;
        };
        if args.len() > 1 {
            let Ok(count) = args[1].parse::<i64>() else {
                ctx.say_embed(embed(colors::RED, "Invalid usage!")).await;
                return;
            };
            let mut size = existing as i64 + 1;
            let mut created = 0;
            while count != created {
                let builder = CreateChannel::new(format!("General-{size}")).kind(ChannelType::Voice).category(category).user_limit(99);
                if let Err(e) = ctx.guild_id.create_channel(ctx.http(), builder).await {
                    tracing::warn!("[AddVc] {e}");
                }
                if size == 50 {
                    break;
                }
                size += 1;
                created += 1;
            }
            ctx.say_embed(embed(colors::GREEN, "Created!")).await;
        }
    }
}
