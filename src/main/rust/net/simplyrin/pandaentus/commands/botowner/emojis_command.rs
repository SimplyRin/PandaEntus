use crate::classes::base_command::{Command, Permission};
use crate::classes::panda_message_event::Ctx;
use crate::utils::util::BOT_USER_AGENT;
use async_trait::async_trait;
use std::time::Duration;
use super::*;

pub struct Emojis;

impl Emojis {
    async fn print(&self, ctx: &Ctx, guild: GuildId) {
        let mut emojis: Vec<(String, EmojiId, String)> = ctx.sctx.cache.guild(guild).map(|g| g.emojis.values().map(|e| (e.name.clone(), e.id, e.url())).collect()).unwrap_or_default();
        emojis.sort_by_key(|e| e.1);
        let message: String = emojis.into_iter().map(|(name, id, url)| format!("{name} -> {id}, {url}\n")).collect();
        if message.chars().count() >= 2000 {
            let file = CreateAttachment::bytes(message.into_bytes(), "emojis.txt");
            if let Err(e) = ctx.channel_id.send_message(ctx.http(), CreateMessage::new().add_file(file)).await {
                tracing::warn!("[Emojis] {e}");
            }
        } else if message.is_empty() {
            ctx.say("絵文字がありません。").await;
        } else {
            ctx.say(message).await;
        }
    }
}

#[async_trait]
impl Command for Emojis {
    fn command(&self) -> &'static str {
        "!emojis"
    }
    fn permission(&self) -> Permission {
        Permission::BotOwner
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        if args.len() > 1 {
            let sub = args[1].to_lowercase();
            let find_guild = |id: &str| id.parse::<u64>().ok().and_then(crate::utils::util::guild_id).filter(|g| ctx.sctx.cache.guilds().contains(g));
            if sub == "listguilds" {
                let mut message = String::from("```\n");
                for id in ctx.sctx.cache.guilds() {
                    if let Some(name) = ctx.sctx.cache.guild(id).map(|g| g.name.clone()) {
                        message += &format!("{id} ({name})\n");
                    }
                }
                ctx.say(message + "```").await;
                return;
            }
            if sub == "list" {
                if args.len() > 2 {
                    match find_guild(&args[2]) {
                        Some(g) => self.print(ctx, g).await,
                        None => {
                            ctx.say("Guild が見つかりませんでした。").await;
                        }
                    }
                    return;
                }
                ctx.say(format!("!emojis {} <guildId>", args[1])).await;
                return;
            }
            if sub == "upload" {
                if args.len() > 4 {
                    let Some(g) = find_guild(&args[2]) else {
                        ctx.say("Guild が見つかりませんでした。").await;
                        return;
                    };
                    match upload_emoji(ctx, g, &args[3], &args[4]).await {
                        Ok(()) => ctx.say("絵文字をアップロードしました。").await,
                        Err(e) => {
                            tracing::warn!("[Emojis] {e:#}");
                            ctx.say("エラーが発生しました").await
                        }
                    };
                    return;
                }
                ctx.say(format!("!emojis {} <guildId> <emojiName> <emojiUrl>", args[1])).await;
                return;
            }
        }
        self.print(ctx, ctx.guild_id).await;
    }
}

async fn upload_emoji(ctx: &Ctx, guild: GuildId, name: &str, url: &str) -> anyhow::Result<()> {
    let parsed = url::Url::parse(url)?;
    if parsed.scheme() != "https" {
        anyhow::bail!("https の URL のみ対応しています");
    }
    let bytes = ctx.app.http_client.get(parsed.clone()).header("user-agent", BOT_USER_AGENT).timeout(Duration::from_secs(30)).send().await?.error_for_status()?.bytes().await?;
    let extension = parsed.path().rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_else(|| "png".into());
    let attachment = CreateAttachment::bytes(bytes.to_vec(), format!("emoji.{extension}"));
    guild.create_emoji(ctx.http(), name, &attachment.to_base64()).await?;
    Ok(())
}
