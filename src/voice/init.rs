use crate::command::{Command, Permission};
use crate::ctx::Ctx;
use async_trait::async_trait;
use super::*;

pub struct Init;

#[async_trait]
impl Command for Init {
    fn command(&self) -> &'static str {
        "!init"
    }
    fn permission(&self) -> Permission {
        Permission::ServerAdministrator
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        if args.len() > 1 && args[1].eq_ignore_ascii_case("confirm") {
            let result: Result<ChannelId, serenity::Error> = async {
                let guild = ctx.guild_id;
                let text_category = guild.create_channel(ctx.http(), CreateChannel::new("Text Channels").kind(ChannelType::Category)).await?;
                let text_channel = guild.create_channel(ctx.http(), CreateChannel::new("general-1").kind(ChannelType::Text).category(text_category.id)).await?;
                let voice_category = guild.create_channel(ctx.http(), CreateChannel::new("Voice Channels").kind(ChannelType::Category)).await?;
                guild.create_channel(ctx.http(), CreateChannel::new("General-1").kind(ChannelType::Voice).category(voice_category.id).user_limit(99)).await?;
                Ok(text_channel.id)
            }
            .await;
            match result {
                Ok(channel) => {
                    let _ = channel.say(ctx.http(), "Bot で必要なカテゴリ、チャンネルを自動作成しました。").await;
                }
                Err(e) => {
                    tracing::warn!("[Init] {e}");
                    ctx.say(format!("チャンネルを作成できませんでした: {e}")).await;
                }
            }
            return;
        }
        ctx.say("!init confirm と入力すると、Bot で必要なカテゴリ、チャンネルを自動的に作成します。\n作成されるチャンネルは以下の通りです。\nカテゴリ: `Text Channels`, `Voice Channels`\nテキストチャンネル: `#general`\nボイスチャンネル: `General-1`").await;
    }
}
