use crate::classes::base_command::{Command, Permission};
use crate::classes::panda_message_event::{slash_args, Ctx};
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
    fn description(&self) -> Option<&'static str> {
        Some("Bot で必要なカテゴリ・チャンネルを作成")
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(
            CreateCommand::new("init").description("Bot で必要なカテゴリ・チャンネルを作成").default_member_permissions(Permissions::MANAGE_GUILD).add_option(
                CreateCommandOption::new(CommandOptionType::String, "確認", "作成する場合は「作成する」を選択").required(false).add_string_choice("作成する", "confirm"),
            ),
        )
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        let args = &slash_args(ctx, args, &["確認"]);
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
