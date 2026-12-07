//! サーバー管理者 (サーバー管理権限を持つユーザー) 専用のコマンド。

use crate::app::App;
use crate::command::{Command, Permission};
use crate::ctx::Ctx;
use crate::guildx;
use crate::util::colors;
use async_trait::async_trait;
use serenity::all::*;
use std::sync::Arc;

pub fn commands() -> Vec<Arc<dyn Command>> {
    vec![Arc::new(AddVc), Arc::new(ChannelManagement), Arc::new(DefaultChannelName), Arc::new(Init), Arc::new(VoiceOnlyChat), Arc::new(VoiceTextChannel), Arc::new(VoiceTimeLog)]
}

fn embed(color: u32, text: impl Into<String>) -> CreateEmbed {
    CreateEmbed::new().colour(Colour::new(color)).description(text)
}

/// 設定の true/false を入れ替えて、新しい値を返す
fn toggle(ctx: &Ctx, path: &str) -> bool {
    let value = !ctx.app.data.get_bool(path, false);
    ctx.app.data.set(path, value);
    ctx.app.data.save_if_dirty();
    value
}

struct AddVc;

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

struct ChannelManagement;

#[async_trait]
impl Command for ChannelManagement {
    fn command(&self) -> &'static str {
        "!channelmanagement"
    }
    fn permission(&self) -> Permission {
        Permission::ServerAdministrator
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        let disabled = toggle(ctx, &format!("Server.{}.DisableChannelManagement", ctx.guild_id.get()));
        ctx.say(format!("通話チャンネル管理機能を **{}** にしました。", if disabled { "無効" } else { "有効" })).await;
    }
}

struct DefaultChannelName;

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
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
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

struct Init;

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

struct VoiceOnlyChat;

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
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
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
    let id = crate::util::channel_id(id.parse().ok()?)?;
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

struct VoiceTextChannel;

#[async_trait]
impl Command for VoiceTextChannel {
    fn command(&self) -> &'static str {
        "!voicetextchannel"
    }
    fn aliases(&self) -> &'static [&'static str] {
        &["!vtc"]
    }
    fn permission(&self) -> Permission {
        Permission::ServerAdministrator
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        let value = toggle(ctx, &format!("Server.{}.EnableVoiceTextChannel", ctx.guild_id.get()));
        ctx.say(format!("通話者用通話チャンネルを **{}** にしました。", if value { "無効" } else { "有効" })).await;
    }
}

struct VoiceTimeLog;

#[async_trait]
impl Command for VoiceTimeLog {
    fn command(&self) -> &'static str {
        "!voicetimelog"
    }
    fn permission(&self) -> Permission {
        Permission::ServerAdministrator
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        let value = toggle(ctx, &format!("Server.{}.NoSendLogTimeLog", ctx.guild_id.get()));
        ctx.say(format!("通話ログ表示を **{}** にしました。", if value { "無効" } else { "有効" })).await;
    }
}
