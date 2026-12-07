//! Bot オーナー専用のコマンド。

use crate::command::{Command, MatchType, Permission};
use crate::ctx::Ctx;
use crate::util::{self, colors, BOT_USER_AGENT};
use async_trait::async_trait;
use serenity::all::*;
use std::sync::Arc;
use std::time::Duration;

pub fn commands() -> Vec<Arc<dyn Command>> {
    vec![Arc::new(Add), Arc::new(SendChat), Arc::new(Disk), Arc::new(Free), Arc::new(SetGame), Arc::new(Calc), Arc::new(Emojis), Arc::new(OutenMaster), Arc::new(Restart), Arc::new(Shutdown)]
}

fn c(color: u32) -> Colour {
    Colour::new(color)
}

fn embed(color: u32, text: impl Into<String>) -> CreateEmbed {
    CreateEmbed::new().colour(c(color)).description(text)
}

struct Add;

#[async_trait]
impl Command for Add {
    fn command(&self) -> &'static str {
        "!add"
    }
    fn permission(&self) -> Permission {
        Permission::BotOwner
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        if args.len() > 3 {
            let base = format!("LocalMessage.{}", ctx.channel_id.get());
            ctx.app.data.set(&format!("{base}.Message"), args[1].clone());
            ctx.app.data.set(&format!("{base}.Value.1"), args[2].clone());
            ctx.app.data.set(&format!("{base}.Value.2"), args[3].clone());
            ctx.app.data.save_if_dirty();
            ctx.say("設定しました。").await;
            return;
        }
        ctx.say("使用方法: !add <メッセージ> <内容1> <内容2>").await;
    }
}

struct SendChat;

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
            let target = args[1].parse::<u64>().ok().and_then(crate::util::channel_id).filter(|id| {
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

struct Disk;

#[async_trait]
impl Command for Disk {
    fn command(&self) -> &'static str {
        "!disk"
    }
    fn permission(&self) -> Permission {
        Permission::BotOwner
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        // Bot を動かしているフォルダがあるディスク
        let (total, usable) = tokio::task::spawn_blocking(|| {
            let cwd = std::env::current_dir().and_then(|p| p.canonicalize()).unwrap_or_default();
            let disks = sysinfo::Disks::new_with_refreshed_list();
            disks.list().iter().filter(|d| cwd.starts_with(d.mount_point())).max_by_key(|d| d.mount_point().as_os_str().len()).map(|d| (d.total_space(), d.available_space())).unwrap_or((0, 0))
        })
        .await
        .unwrap_or((0, 0));
        let used = total.saturating_sub(usable);
        let percent = (used * 100).checked_div(total).unwrap_or(0);
        let color = if percent >= 80 {
            colors::RED
        } else if percent >= 60 {
            colors::YELLOW
        } else {
            colors::GREEN
        };
        let e = CreateEmbed::new()
            .colour(c(color))
            .author(CreateEmbedAuthor::new(format!("Disk usage ({percent}/100%)")))
            .field("Size", util::format_size(total as f64), true)
            .field("Used", util::format_size(used as f64), true)
            .field("Free", util::format_size(usable as f64), true);
        ctx.say_embed(e).await;
    }
}

struct Free;

#[async_trait]
impl Command for Free {
    fn command(&self) -> &'static str {
        "!free"
    }
    fn permission(&self) -> Permission {
        Permission::BotOwner
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        let (total, available, swap_total, swap_used) = tokio::task::spawn_blocking(|| {
            let mut system = sysinfo::System::new();
            system.refresh_memory();
            (system.total_memory(), system.available_memory(), system.total_swap(), system.used_swap())
        })
        .await
        .unwrap_or((0, 0, 0, 0));
        let used = total.saturating_sub(available);
        let swap_free = swap_total.saturating_sub(swap_used);
        let e = CreateEmbed::new()
            .colour(c(colors::YELLOW))
            .author(CreateEmbedAuthor::new("Ram usage"))
            .field("Total", util::format_size(total as f64), true)
            .field("Used", util::format_size(used as f64), true)
            .field("Free", util::format_size(available as f64), true)
            .field("Swap Total", util::format_size(swap_total as f64), true)
            .field("Swap Used", util::format_size(swap_used as f64), true)
            .field("Swap Free", util::format_size(swap_free as f64), true);
        ctx.say_embed(e).await;
    }
}

struct SetGame;

#[async_trait]
impl Command for SetGame {
    fn command(&self) -> &'static str {
        "!setgame"
    }
    fn permission(&self) -> Permission {
        Permission::BotOwner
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

struct Calc;

#[async_trait]
impl Command for Calc {
    fn command(&self) -> &'static str {
        "="
    }
    fn match_type(&self) -> MatchType {
        MatchType::StartsWith
    }
    fn permission(&self) -> Permission {
        Permission::BotOwner
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        // "=1 + 1" のように空白を入れた式も、1 つの式として扱う
        let input = args.join("").replace('=', "");
        if input.is_empty() {
            ctx.say_embed(embed(colors::RED, "使用方法: =<計算式>\n=1+1")).await;
            return;
        }
        match crate::calc::calculate(&input) {
            Some(result) => ctx.say(format!("結果: **{result}**")).await,
            None => ctx.say("計算できませんでした。").await,
        };
    }
}

struct Emojis;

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
            let find_guild = |id: &str| id.parse::<u64>().ok().and_then(crate::util::guild_id).filter(|g| ctx.sctx.cache.guilds().contains(g));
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

struct OutenMaster;

#[async_trait]
impl Command for OutenMaster {
    fn command(&self) -> &'static str {
        "!outenmaster"
    }
    fn description(&self) -> Option<&'static str> {
        Some("これであなたも横転マスター！")
    }
    fn permission(&self) -> Permission {
        Permission::BotOwner
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        if let Some(i) = args.get(1).and_then(|s| s.parse::<i64>().ok()) {
            ctx.app.data.set("OutenMaster", i);
            ctx.app.data.save_if_dirty();
            ctx.say(format!("おうてんマスターの数を {i} に設定しました。")).await;
            return;
        }
        ctx.say("おうてんマスターの数を設定するには、`!outenmaster <数>` の形式でコマンドを実行してください。").await;
    }
}

struct Restart;

#[async_trait]
impl Command for Restart {
    fn command(&self) -> &'static str {
        "!restart"
    }
    fn description(&self) -> Option<&'static str> {
        Some("Bot を再起動します。")
    }
    fn permission(&self) -> Permission {
        Permission::BotOwner
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        let app = &ctx.app;
        if args.len() > 1 {
            if args[1].eq_ignore_ascii_case("now") {
                let name = crate::restart::script_name(&app.config);
                if crate::restart::start_script(&app.config).is_none() {
                    ctx.say(format!("再起動用のスクリプト ({name}) が見つかりません。config.yml の Bot.Restart-Script を確認してください。")).await;
                    return;
                }
                ctx.say("再起動しています...。").await;
                if !crate::restart::schedule_restart(&app.config) {
                    ctx.say("再起動の用意に失敗しました。").await;
                    return;
                }
                app.exit(0);
            }
            if args[1].eq_ignore_ascii_case("inactive") {
                ctx.say("この機能はまだ実装されていません。").await;
                return;
            }
        }
        ctx.say("使用方法: !restart <now|inactive>\n- now: Bot を今すぐ再起動します。\n- inactive: 通話が進行している場合、全ての通話が終了した時 Bot を再起動します。").await;
    }
}

struct Shutdown;

#[async_trait]
impl Command for Shutdown {
    fn command(&self) -> &'static str {
        "!shutdown"
    }
    fn permission(&self) -> Permission {
        Permission::BotOwner
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        ctx.say(":wave:").await;
        // 意図した停止なので、再起動しない終了コードにする (systemd の RestartPreventExitStatus)
        ctx.app.stop();
    }
}
