//! コマンドを実行したときの文脈 (メッセージ / スラッシュコマンドのどちらでも同じように返信できる)。

use crate::app::App;
use crate::utils::guildx;
use anyhow::{anyhow, Result};
use serenity::all::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// 個人チャット (DM) で実行したときの `Ctx::guild_id`。DM で使えるコマンド ([`Command::dm`]) は使わないこと
///
/// [`Command::dm`]: crate::classes::base_command::Command::dm
pub const DM_GUILD: GuildId = GuildId::new(1);

pub struct Ctx {
    pub app: Arc<App>,
    pub sctx: Context,
    /// 個人チャット (DM) のときは [`DM_GUILD`] (存在しないサーバー)
    pub guild_id: GuildId,
    pub channel_id: ChannelId,
    pub user: User,
    /// サーバーでの表示名
    pub member_name: String,
    pub message: Option<Message>,
    pub slash: Option<CommandInteraction>,
    /// スラッシュコマンドを「考え中」で受け付け済みか
    pub deferred: bool,
    responded: AtomicBool,
}

impl Ctx {
    #[allow(clippy::too_many_arguments)]
    pub fn new(app: Arc<App>, sctx: Context, guild_id: GuildId, channel_id: ChannelId, user: User, member_name: String, message: Option<Message>, slash: Option<CommandInteraction>, deferred: bool) -> Ctx {
        Ctx { app, sctx, guild_id, channel_id, user, member_name, message, slash, deferred, responded: AtomicBool::new(false) }
    }

    pub fn http(&self) -> &Http {
        &self.sctx.http
    }

    pub fn is_slash(&self) -> bool {
        self.slash.is_some()
    }

    pub fn has_responded(&self) -> bool {
        self.responded.load(Ordering::SeqCst)
    }

    /// スラッシュコマンドのオプション (文字列、ユーザー ID、数値は文字列にして返す)
    pub fn slash_option(&self, name: &str) -> Option<String> {
        let slash = self.slash.as_ref()?;
        for option in slash.data.options() {
            if option.name != name {
                continue;
            }
            return match option.value {
                ResolvedValue::String(s) => Some(s.to_string()),
                ResolvedValue::Integer(i) => Some(i.to_string()),
                ResolvedValue::Number(n) => Some(n.to_string()),
                ResolvedValue::Boolean(b) => Some(b.to_string()),
                ResolvedValue::User(u, _) => Some(u.id.get().to_string()),
                ResolvedValue::Channel(c) => Some(c.id.get().to_string()),
                ResolvedValue::Role(r) => Some(r.id.get().to_string()),
                _ => None,
            };
        }
        None
    }

    /// Bot のメッセージの返信。スラッシュコマンドの場合、最初の 1 回は応答として、2 回目以降はフォローアップとして送る。
    pub async fn reply_with(&self, content: Option<String>, embeds: Vec<CreateEmbed>) -> Result<Message> {
        if let Some(slash) = &self.slash {
            let first = !self.responded.swap(true, Ordering::SeqCst);
            if first {
                if self.deferred {
                    let mut edit = EditInteractionResponse::new();
                    if let Some(c) = content {
                        edit = edit.content(c);
                    }
                    if !embeds.is_empty() {
                        edit = edit.embeds(embeds);
                    }
                    return Ok(slash.edit_response(self.http(), edit).await?);
                }
                let mut message = CreateInteractionResponseMessage::new();
                if let Some(c) = content {
                    message = message.content(c);
                }
                if !embeds.is_empty() {
                    message = message.embeds(embeds);
                }
                slash.create_response(self.http(), CreateInteractionResponse::Message(message)).await?;
                return Ok(slash.get_response(self.http()).await?);
            }
            let mut followup = CreateInteractionResponseFollowup::new();
            if let Some(c) = content {
                followup = followup.content(c);
            }
            if !embeds.is_empty() {
                followup = followup.embeds(embeds);
            }
            return Ok(slash.create_followup(self.http(), followup).await?);
        }
        let mut message = CreateMessage::new();
        if let Some(c) = content {
            message = message.content(c);
        }
        if !embeds.is_empty() {
            message = message.embeds(embeds);
        }
        Ok(self.channel_id.send_message(self.http(), message).await?)
    }

    pub async fn reply(&self, text: impl Into<String>) -> Result<Message> {
        self.reply_with(Some(text.into()), Vec::new()).await
    }

    pub async fn reply_embed(&self, embed: CreateEmbed) -> Result<Message> {
        self.reply_with(None, vec![embed]).await
    }

    /// 返信の失敗はログに出すだけにする
    pub async fn say(&self, text: impl Into<String>) -> Option<Message> {
        log_err(self.reply(text).await)
    }

    pub async fn say_embed(&self, embed: CreateEmbed) -> Option<Message> {
        log_err(self.reply_embed(embed).await)
    }

    /// 赤い Embed でエラーを返す
    pub async fn error_embed(&self, text: impl Into<String>) -> Option<Message> {
        self.say_embed(CreateEmbed::new().colour(Colour::RED).description(text)).await
    }

    /// 実行したユーザーが参加しているボイスチャンネル
    pub fn voice_channel(&self) -> Option<ChannelId> {
        guildx::voice_channel_of(&self.sctx.cache, self.guild_id, self.user.id)
    }

    pub fn voice_channel_name(&self, channel: ChannelId) -> String {
        self.sctx.cache.guild(self.guild_id).and_then(|g| g.channels.get(&channel).map(|c| c.name.clone())).unwrap_or_default()
    }

    /// スラッシュコマンドを受け付けたまま何も返していなければ、応答を返して「考え中」を終わらせる
    pub async fn finish(&self) {
        if self.slash.is_some() && !self.has_responded() {
            let _ = self.reply("✅").await;
        }
    }
}

pub fn log_err<T>(result: Result<T>) -> Option<T> {
    match result {
        Ok(v) => Some(v),
        Err(e) => {
            tracing::warn!("[Discord] {e:#}");
            None
        }
    }
}

#[allow(dead_code)]
pub fn err(message: &str) -> anyhow::Error {
    anyhow!("{message}")
}

pub fn arg_or_slash(ctx: &Ctx, args: &[String], name: &str, command: &str) -> Vec<String> {
    if ctx.is_slash() {
        vec![command.to_string(), ctx.slash_option(name).unwrap_or_else(|| ctx.user.id.get().to_string())]
    } else {
        args.to_vec()
    }
}

/// スラッシュコマンドのときは、オプション names の値を順に並べて `!command` 形式の引数にする。
/// 未指定のオプションは飛ばす。メッセージのコマンドのときは args をそのまま返す。
pub fn slash_args(ctx: &Ctx, args: &[String], names: &[&str]) -> Vec<String> {
    if !ctx.is_slash() {
        return args.to_vec();
    }
    let first = args.first().cloned().unwrap_or_default();
    std::iter::once(first).chain(names.iter().filter_map(|name| ctx.slash_option(name))).collect()
}

pub fn usage(args: &[String], rest: &str) -> String {
    format!("使用方法: {} {rest}", args.first().cloned().unwrap_or_default())
}
