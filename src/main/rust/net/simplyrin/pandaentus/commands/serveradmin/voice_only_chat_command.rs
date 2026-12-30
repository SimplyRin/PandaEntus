use crate::app::App;
use crate::classes::base_command::{Command, Permission};
use crate::classes::panda_message_event::{slash_args, Ctx};
use async_trait::async_trait;
use super::*;

pub struct VoiceOnlyChat;

#[async_trait]
impl Command for VoiceOnlyChat {
    fn command(&self) -> &'static str {
        "!voiceonlychat"
    }
    fn description(&self) -> Option<&'static str> {
        Some("通話に参加しているユーザーのみが送信することのできる専用のテキストチャンネルを作成します。")
    }
    fn permission(&self) -> Permission {
        Permission::ServerAdministrator
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(
            CreateCommand::new("voiceonlychat")
                .description("通話参加者専用のテキストチャンネルを作成・削除します")
                .default_member_permissions(Permissions::MANAGE_GUILD)
                .add_option(CreateCommandOption::new(CommandOptionType::String, "操作", "作成または削除").required(true).add_string_choice("作成", "create").add_string_choice("削除", "delete"))
                .add_option(CreateCommandOption::new(CommandOptionType::String, "チャンネル名", "作成するチャンネルの名前").required(false)),
        )
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        let args = &slash_args(ctx, args, &["操作", "チャンネル名"]);
        let name = self.command();
        let guild = ctx.guild_id;
        let id_path = format!("VoiceOnlyChat.{}.ID", guild.get());
        if args.len() > 1 {
            if args[1].eq_ignore_ascii_case("create") {
                if args.len() > 2 {
                    match guild.create_channel(ctx.http(), CreateChannel::new(&args[2]).kind(ChannelType::Text)).await {
                        Ok(channel) => {
                            ctx.app.data.set(&id_path, channel.id.get().to_string());
                            ctx.app.data.save_if_dirty();
                            ctx.say(format!("通話参加者専用テキストチャンネルを作成しました。( <#{}> )\nデフォルトではユーザーがチャンネルへのメッセージを送信できないよう権限を設定してください。", channel.id.get())).await;
                        }
                        Err(e) => {
                            ctx.say(format!("チャンネルを作成できませんでした: {e}")).await;
                        }
                    }
                    return;
                }
                ctx.say(format!("使用方法: {name} create <チャンネル名>")).await;
                return;
            }
            if args[1].eq_ignore_ascii_case("delete") {
                let channel = voice_only_channel(&ctx.app, guild);
                let Some(channel) = channel else {
                    ctx.say(format!("このサーバーでは、通話参加者専用テキストチャンネルがまだ作成されていません。\n{name} を使用してチャンネルを作成してください。")).await;
                    return;
                };
                if let Err(e) = channel.delete(ctx.http()).await {
                    ctx.say(format!("チャンネルを削除できませんでした: {e}")).await;
                    return;
                }
                ctx.app.data.remove(&format!("VoiceOnlyChat.{}.Role", guild.get()));
                ctx.app.data.remove(&id_path);
                ctx.app.data.save_if_dirty();
                ctx.say("通話参加者専用テキストチャンネルを削除しました。").await;
                return;
            }
        }
        ctx.say(format!("使用方法: {name} <create|delete> [チャンネル名]")).await;
    }
}

/// 通話参加者専用テキストチャンネル (作成済みで、まだ存在するもの)
fn voice_only_channel(app: &App, guild: GuildId) -> Option<ChannelId> {
    let id = app.data.get_nonempty(&format!("VoiceOnlyChat.{}.ID", guild.get()))?;
    let id = crate::utils::util::channel_id(id.parse().ok()?)?;
    let exists = app.cache().guild(guild).map(|g| g.channels.get(&id).map(|c| c.kind == ChannelType::Text).unwrap_or(false)).unwrap_or(false);
    exists.then_some(id)
}

/// 通話参加者専用テキストチャンネルでの送信権限を許可/拒否する (通話に参加した/抜けたとき)
pub async fn update_send_permission(app: &App, guild: GuildId, user: UserId, allowed: bool) {
    let Some(channel) = voice_only_channel(app, guild) else { return };
    let (allow, deny) = if allowed { (Permissions::SEND_MESSAGES, Permissions::empty()) } else { (Permissions::empty(), Permissions::SEND_MESSAGES) };
    let overwrite = PermissionOverwrite { allow, deny, kind: PermissionOverwriteType::Member(user) };
    if let Err(e) = channel.create_permission(app.http(), overwrite).await {
        tracing::warn!("[VoiceOnlyChat] 送信権限を更新できませんでした: {e}");
    }
}
