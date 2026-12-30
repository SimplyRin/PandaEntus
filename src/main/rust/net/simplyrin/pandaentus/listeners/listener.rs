//! Discord のイベントを受け取って、各機能へ振り分ける。

use crate::app::App;
use crate::classes::base_command::{Command, MatchType, Permission};
use crate::classes::panda_message_event::{Ctx, DM_GUILD};
use crate::utils::guildx;
use crate::listeners::{activity_listener as activity, reaction_listener, voice_listener};
use async_trait::async_trait;
use serenity::all::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

pub struct Handler {
    pub app: Arc<App>,
    ready_done: AtomicBool,
    cache_ready_done: AtomicBool,
}

impl Handler {
    pub fn new(app: Arc<App>) -> Handler {
        Handler { app, ready_done: AtomicBool::new(false), cache_ready_done: AtomicBool::new(false) }
    }
}

/// コマンドの名前やエイリアスに、入力の先頭の単語が一致するか
fn matches(command: &dyn Command, first: &str) -> bool {
    let first = first.to_lowercase();
    std::iter::once(command.command()).chain(command.aliases().iter().copied()).any(|name| {
        let name = name.to_lowercase();
        match command.match_type() {
            MatchType::EqualsIgnoreCase => first == name,
            MatchType::StartsWith => first.starts_with(&name),
            MatchType::Contains => first.contains(&name),
        }
    })
}

/// コマンドを実行する権限があるか
fn permitted(app: &App, sctx: &Context, command: &dyn Command, guild: GuildId, channel: ChannelId, user: UserId) -> bool {
    match command.permission() {
        Permission::Everyone => true,
        Permission::BotOwner => app.is_bot_owner(user),
        Permission::ServerAdministrator => sctx.cache.guild(guild).map(|g| guildx::user_has_permission(&g, user, channel, Permissions::MANAGE_GUILD)).unwrap_or(false),
    }
}

#[async_trait]
impl EventHandler for Handler {
    async fn ready(&self, ctx: Context, ready: Ready) {
        let app = &self.app;
        tracing::info!("{} としてログインしました。", ready.user.name);
        ctx.set_presence(Some(ActivityData::playing("🐼 on Rust 🦀")), OnlineStatus::Online);
        if self.ready_done.swap(true, Ordering::SeqCst) {
            return;
        }
        // スラッシュコマンドの登録
        // DM で使えないコマンドは、DM のコマンド一覧に出さない
        let definitions: Vec<CreateCommand> =
            app.commands.get().map(|c| c.iter().filter_map(|c| c.slash().map(|s| if c.dm() { s } else { s.dm_permission(false) })).collect()).unwrap_or_default();
        let count = definitions.len();
        match serenity::all::Command::set_global_commands(&ctx.http, definitions).await {
            Ok(list) => tracing::info!("コマンドを登録しました。スラッシュコマンド: {} / {count}", list.len()),
            Err(e) => tracing::error!("スラッシュコマンドを登録できませんでした: {e}"),
        }
    }

    async fn cache_ready(&self, _ctx: Context, guilds: Vec<GuildId>) {
        if self.cache_ready_done.swap(true, Ordering::SeqCst) {
            return;
        }
        let app = self.app.clone();
        for id in &guilds {
            if let Some(g) = app.cache().guild(*id) {
                tracing::info!("{}@{}", g.name, g.id.get());
                activity::sync_guild(&app, &g);
            }
        }
        activity::start_recorder(app.clone());
        // アキネーターの、一定時間操作がないゲームの終了
        let akinator_app = app.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(60)).await;
                akinator_app.game.akinator.expire_idle(&akinator_app).await;
            }
        });
        // 再起動の前に読み上げていたボイスチャンネルへ再接続する
        tokio::spawn(async move { app.tts.restore_sessions(&app).await });
    }

    async fn guild_create(&self, ctx: Context, guild: Guild, _is_new: Option<bool>) {
        // 大きなサーバーは、メンバーが全員は送られてこないので、取得を依頼する
        ctx.shard.chunk_guild(guild.id, None, true, ChunkGuildFilter::None, None);
        if self.cache_ready_done.load(Ordering::SeqCst) {
            activity::sync_guild(&self.app, &guild);
        }
    }

    async fn presence_update(&self, _ctx: Context, new_data: Presence) {
        activity::on_presence_update(&self.app, &new_data);
    }

    async fn voice_state_update(&self, _ctx: Context, old: Option<VoiceState>, new: VoiceState) {
        let app = &self.app;
        let guild = new.guild_id;
        let left = old.as_ref().and_then(|o| o.channel_id);
        let moved = left != new.channel_id;
        if let Some(guild) = guild {
            if new.channel_id.is_none() && new.user_id == app.bot_id() {
                app.music.on_disconnected(app, guild).await;
            }
        }
        voice_listener::on_voice_state_update(app, old, new).await;
        // 先に退出すると通話の終了処理が 2 回行われるので、voice_listener のあとに行う
        if let Some(guild) = guild.filter(|_| moved) {
            app.tts.on_voice_update(app, guild, left).await;
            if left.is_some() && left == app.bot_voice_channel(guild) {
                app.leave_if_alone(guild).await;
            }
        }
    }

    async fn reaction_add(&self, _ctx: Context, reaction: Reaction) {
        let app = &self.app;
        app.game.wordwolf.on_reaction(app, &reaction).await;
        reaction_listener::on_reaction_add(app, &reaction).await;
    }

    async fn message(&self, ctx: Context, msg: Message) {
        let app = &self.app;
        if msg.author.bot {
            return;
        }
        let guild_id = match msg.guild_id {
            Some(guild_id) => {
                app.game.akinator.on_message(app, &msg).await;
                app.tts.on_message(app, &ctx, &msg).await;
                guild_id
            }
            None => {
                // 個人チャット (ワードウルフの投票と、DM で使えるコマンド)
                app.game.wordwolf.on_dm(app, &msg).await;
                DM_GUILD
            }
        };
        let dm = guild_id == DM_GUILD;

        // Java の String#split と同様に、末尾の空要素は取り除く
        let mut args: Vec<String> = msg.content.split(' ').map(String::from).collect();
        while args.last().map(|a| a.is_empty()).unwrap_or(false) {
            args.pop();
        }
        if args.is_empty() {
            return;
        }
        let Some(commands) = app.commands.get() else { return };
        let member_name = if dm { None } else { ctx.cache.guild(guild_id).and_then(|g| guildx::effective_name(&g, msg.author.id)) }
            .unwrap_or_else(|| msg.author.global_name.clone().unwrap_or_else(|| msg.author.name.clone()));
        for command in commands {
            // 名前やエイリアスが複数一致しても、1 つのコマンドは 1 回だけ実行する
            if !matches(command.as_ref(), &args[0]) || (dm && !command.dm()) {
                continue;
            }
            if !permitted(app, &ctx, command.as_ref(), guild_id, msg.channel_id, msg.author.id) {
                continue;
            }
            tracing::info!("{} ({}), Executed: {}", msg.author.name, msg.author.id.get(), msg.content);
            let command = command.clone();
            let app = app.clone();
            let ctx = ctx.clone();
            let args = args.clone();
            let msg = msg.clone();
            let member_name = member_name.clone();
            tokio::spawn(async move {
                if command.send_typing() {
                    let _ = msg.channel_id.broadcast_typing(&ctx.http).await;
                }
                let c = Ctx::new(app, ctx, guild_id, msg.channel_id, msg.author.clone(), member_name, Some(msg), None, false);
                command.execute(&c, &args).await;
            });
        }
    }

    async fn interaction_create(&self, ctx: Context, interaction: Interaction) {
        let app = &self.app;
        match interaction {
            Interaction::Command(cmd) => {
                let guild_id = cmd.guild_id.unwrap_or(DM_GUILD);
                let dm = guild_id == DM_GUILD;
                if cmd.user.bot {
                    return;
                }
                let first = format!("!{}", cmd.data.name);
                let Some(commands) = app.commands.get() else { return };
                let member_name = cmd.member.as_ref().map(|m| m.display_name().to_string()).unwrap_or_else(|| cmd.user.name.clone());
                let mut found = false;
                for command in commands {
                    if command.slash().is_none() || !matches(command.as_ref(), &first) || (dm && !command.dm()) {
                        continue;
                    }
                    found = true;
                    if !permitted(app, &ctx, command.as_ref(), guild_id, cmd.channel_id, cmd.user.id) {
                        let message = CreateInteractionResponseMessage::new().content("このコマンドを実行する権限がありません。").ephemeral(true);
                        if let Err(e) = cmd.create_response(&ctx.http, CreateInteractionResponse::Message(message)).await {
                            tracing::warn!("[Discord] {e}");
                        }
                        continue;
                    }
                    tracing::info!("{}@{}, {}: {} ({first})", ctx.cache.guild(guild_id).map(|g| g.name.clone()).unwrap_or_default(), guild_id.get(), cmd.user.name, cmd.data.name);
                    let command = command.clone();
                    let app = app.clone();
                    let ctx = ctx.clone();
                    let cmd = cmd.clone();
                    let first = first.clone();
                    let member_name = member_name.clone();
                    tokio::spawn(async move {
                        let deferred = command.defer_slash();
                        if deferred {
                            if let Err(e) = cmd.defer(&ctx.http).await {
                                tracing::warn!("[Discord] {e}");
                                return;
                            }
                        }
                        let c = Ctx::new(app, ctx, guild_id, cmd.channel_id, cmd.user.clone(), member_name, None, Some(cmd), deferred);
                        command.execute(&c, &[first]).await;
                        if deferred {
                            c.finish().await;
                        }
                    });
                }
                if !found {
                    tracing::warn!("未登録のスラッシュコマンドです: {}", cmd.data.name);
                }
            }
            Interaction::Component(component) => {
                app.game.akinator.on_component(app, &component).await;
            }
            _ => {}
        }
    }
}
