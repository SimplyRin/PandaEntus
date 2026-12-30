//! 通話の参加・移動・退出の処理。
//!
//! - 通話ログ (通話時間・開始/終了時刻) の送信
//! - 「Voice Channels」カテゴリのボイスチャンネルの自動管理 (全部埋まったら増やし、全員が抜けたら作り直す)
//! - 通話参加者専用テキストチャンネルの送信権限、ゲームに合わせたチャンネル名の変更

use crate::app::App;
use crate::utils::guildx;
use crate::utils::util::{self, colors};
use dashmap::DashMap;
use serenity::all::*;
use std::sync::{Arc, OnceLock};

/// JDA のイベントは 1 つずつ順番に処理されていた。チャンネルの作成・削除が重ならないよう、同じように順番に処理する
/// (サーバーごと。ほかのサーバーの処理は待たない)
fn guild_lock(guild: GuildId) -> Arc<tokio::sync::Mutex<()>> {
    static LOCKS: OnceLock<DashMap<GuildId, Arc<tokio::sync::Mutex<()>>>> = OnceLock::new();
    LOCKS.get_or_init(Default::default).entry(guild).or_default().clone()
}

struct VoiceCh {
    id: ChannelId,
    created: Timestamp,
    members: Vec<UserId>,
    /// Bot 以外のメンバーの数
    humans: usize,
}

struct CategoryInfo {
    id: ChannelId,
    name: String,
    channels: Vec<VoiceCh>,
}

impl CategoryInfo {
    fn contains(&self, channel: ChannelId) -> bool {
        self.channels.iter().any(|c| c.id == channel)
    }
}

fn snapshot(app: &App, guild: GuildId) -> Option<CategoryInfo> {
    let g = app.cache().guild(guild)?;
    let id = guildx::voice_category(&g)?;
    let name = g.channels.get(&id)?.name.clone();
    let channels = guildx::category_voice_channels(&g, id)
        .into_iter()
        .map(|c| {
            let members = guildx::members_in(&g, c.id);
            let humans = members.iter().filter(|u| !guildx::is_bot(&g, **u)).count();
            VoiceCh { id: c.id, created: c.id.created_at(), members, humans }
        })
        .collect();
    Some(CategoryInfo { id, name, channels })
}

fn guild_label(app: &App, guild: GuildId) -> String {
    format!("{}@{}", app.cache().guild(guild).map(|g| g.name.clone()).unwrap_or_default(), guild.get())
}

fn member_label(app: &App, guild: GuildId, user: UserId) -> String {
    let name = app.cache().guild(guild).and_then(|g| guildx::effective_name(&g, user)).unwrap_or_default();
    format!("{name}@{}", user.get())
}

fn channel_name(app: &App, guild: GuildId, channel: ChannelId) -> String {
    app.cache().guild(guild).and_then(|g| g.channels.get(&channel).map(|c| c.name.clone())).unwrap_or_default()
}

fn parent_name(app: &App, guild: GuildId, channel: ChannelId) -> Option<String> {
    let g = app.cache().guild(guild)?;
    let parent = g.channels.get(&channel)?.parent_id?;
    g.channels.get(&parent).map(|c| c.name.clone())
}

/// ボイスチャンネルの参加状態が変わったとき
pub async fn on_voice_state_update(app: &Arc<App>, old: Option<VoiceState>, new: VoiceState) {
    let Some(guild) = new.guild_id else { return };
    let joined = new.channel_id;
    let left = old.as_ref().and_then(|o| o.channel_id);
    if joined == left {
        // ミュートの切り替えなど
        return;
    }
    let user = new.user_id;
    let is_bot = new.member.as_ref().map(|m| m.user.bot).unwrap_or_else(|| app.cache().guild(guild).map(|g| guildx::is_bot(&g, user)).unwrap_or(false));
    let lock = guild_lock(guild);
    let _guard = lock.lock().await;
    match (joined, left) {
        (Some(joined), Some(left)) => on_move(app, guild, user, is_bot, joined, left).await,
        (Some(joined), None) => on_join(app, guild, user, is_bot, joined).await,
        (None, Some(left)) => on_leave(app, guild, user, is_bot, left).await,
        (None, None) => {}
    }
}

async fn on_join(app: &Arc<App>, guild: GuildId, user: UserId, is_bot: bool, joined: ChannelId) {
    if is_bot {
        return;
    }
    app.vc_names.joined_channel.insert((guild.get(), user.get()), joined.get());
    // プレイ中のゲームに合わせて、チャンネル名を変える
    let games = app.activity_games.get(&format!("{}-{}", guild.get(), user.get())).map(|g| g.clone());
    if let Some(games) = games.filter(|g| !g.is_empty()) {
        app.vc_names.update(app, guild, user, Some(games));
    }
    // 通話参加者専用チャンネル管理
    crate::commands::serveradmin::voice_only_chat_command::update_send_permission(app, guild, user, true).await;

    let Some(category) = snapshot(app, guild) else { return };
    if let Some(parent) = parent_name(app, guild, joined) {
        if category.name != parent {
            return;
        }
    }
    tracing::info!("[{}] #{} JOINED: {}", guild_label(app, guild), channel_name(app, guild, joined), member_label(app, guild, user));
    app.time_manager.joined(user.get());
    check(app, guild).await;
    if snapshot(app, guild).map(|c| c.channels.iter().any(|ch| ch.members.contains(&user))).unwrap_or(false) {
        app.call_times.join(guild.get(), user.get());
    }
}

async fn on_move(app: &Arc<App>, guild: GuildId, user: UserId, is_bot: bool, joined: ChannelId, left: ChannelId) {
    if is_bot {
        return;
    }
    app.vc_names.update(app, guild, user, None);
    app.vc_names.joined_channel.insert((guild.get(), user.get()), joined.get());
    let Some(category) = snapshot(app, guild) else { return };
    let has_member = category.channels.iter().any(|c| c.members.contains(&user));
    if has_member {
        tracing::info!("Join @ {}", member_label(app, guild, user));
        app.call_times.join(guild.get(), user.get());
    } else {
        app.call_times.quit(guild.get(), user.get());
        app.time_manager.quit(user.get());
        tracing::info!("Quit @ {}", member_label(app, guild, user));
        if app.cache().guild(guild).map(|g| g.channels.contains_key(&left)).unwrap_or(false) {
            quit_member(app, guild, &category, None, user, left, false).await;
        }
    }
    check(app, guild).await;
}

async fn on_leave(app: &Arc<App>, guild: GuildId, user: UserId, is_bot: bool, left: ChannelId) {
    if is_bot {
        // 自分 (Bot) が退出したときは、保留していた通話の終了処理を行う (他に通話している人がいなければ、通話ログの送信とチャンネルの作り直し)
        if user == app.bot_id() {
            let Some(category) = snapshot(app, guild) else { return };
            if !app.cache().guild(guild).map(|g| g.channels.contains_key(&left)).unwrap_or(false) {
                return;
            }
            let parent = parent_name(app, guild, left);
            quit_member(app, guild, &category, parent, user, left, true).await;
        }
        return;
    }
    // 通話参加者専用チャンネル管理
    crate::commands::serveradmin::voice_only_chat_command::update_send_permission(app, guild, user, false).await;
    app.vc_names.update(app, guild, user, None);
    app.vc_names.joined_channel.remove(&(guild.get(), user.get()));
    app.time_manager.quit(user.get());
    let Some(category) = snapshot(app, guild) else { return };
    app.call_times.quit(guild.get(), user.get());
    if !app.cache().guild(guild).map(|g| g.channels.contains_key(&left)).unwrap_or(false) {
        return;
    }
    let parent = parent_name(app, guild, left);
    quit_member(app, guild, &category, parent, user, left, true).await;
}

/// 全てのボイスチャンネルが埋まったら、新しいボイスチャンネルを作る
async fn check(app: &Arc<App>, guild: GuildId) {
    let Some(category) = snapshot(app, guild) else { return };
    // Bot 以外のメンバーがいるチャンネルの数
    let count = category.channels.iter().filter(|c| c.humans > 0).count();
    if app.data.get_bool(&format!("Server.{}.DisableChannelManagement", guild.get()), false) || category.channels.len() != count {
        return;
    }
    let (allowed, bitrate) = {
        let Some(g) = app.cache().guild(guild) else { return };
        (guildx::self_has_permission(&g, app.bot_id(), category.id, Permissions::MANAGE_CHANNELS), guildx::max_bitrate(&g))
    };
    // チャンネルの管理権限がない場合は作成しない
    if !allowed {
        tracing::warn!("[{}] Missing permission: MANAGE_CHANNEL ({})", guild_label(app, guild), category.name);
        return;
    }
    let name = format!("{}-{}", guildx::voice_channel_base_name(&category.name), count + 1);
    let builder = CreateChannel::new(name).kind(ChannelType::Voice).category(category.id).user_limit(99).bitrate(bitrate);
    if let Err(e) = guild.create_channel(app.http(), builder).await {
        tracing::warn!("[{}] ボイスチャンネルを作成できませんでした: {e}", guild_label(app, guild));
    }
}

async fn quit_member(app: &Arc<App>, guild: GuildId, category: &CategoryInfo, parent: Option<String>, user: UserId, left: ChannelId, leave_event: bool) {
    tracing::info!("[{}] #{} LEAVE: {}", guild_label(app, guild), channel_name(app, guild, left), member_label(app, guild, user));
    if leave_event {
        match parent {
            None => return,
            Some(p) if p != category.name => return,
            _ => {}
        }
    }
    if category.channels.len() == 1 {
        return;
    }
    // 最新の状態で確認し直す
    let Some(category) = snapshot(app, guild) else { return };
    // Bot が通話に参加している間は、通話を終了せず (通話ログの送信なし)、チャンネルの作り直しもしない。
    // 作り直すと Bot が入っているチャンネルが削除されて、再生中の音楽が止まってしまうため。
    // Bot が退出したときに on_leave から再度ここに来て、終了処理が行われる。
    if let Some(bot_channel) = app.bot_voice_channel(guild) {
        if category.contains(bot_channel) {
            tracing::info!("[{}] Bot が #{} に参加しているため、通話の終了処理を保留します", guild_label(app, guild), channel_name(app, guild, bot_channel));
            return;
        }
    }
    // 全てのチャンネルが空になったら通話ログを送信し、チャンネルを作り直す
    if category.channels.iter().any(|c| c.humans > 0) {
        return;
    }
    if let Err(e) = send_call_log(app, guild, &category).await {
        app.post_error(&format!("{e:#}")).await;
    }
    if app.data.get_bool(&format!("Server.{}.DisableChannelManagement", guild.get()), false) {
        return;
    }
    // 途中で削除に失敗してチャンネルが中途半端に残らないよう、先に全チャンネルの管理権限を確認する
    let (can_manage, bitrate) = {
        let Some(g) = app.cache().guild(guild) else { return };
        let bot = app.bot_id();
        let all = guildx::self_has_permission(&g, bot, category.id, Permissions::MANAGE_CHANNELS) && category.channels.iter().all(|c| guildx::self_has_permission(&g, bot, c.id, Permissions::MANAGE_CHANNELS));
        (all, guildx::max_bitrate(&g))
    };
    if !can_manage {
        tracing::warn!("[{}] Missing permission: MANAGE_CHANNEL ({})", guild_label(app, guild), category.name);
        return;
    }
    for channel in &category.channels {
        if let Err(e) = channel.id.delete(app.http()).await {
            app.post_error(&format!("{e}")).await;
            return;
        }
    }
    let name = format!("{}-1", guildx::voice_channel_base_name(&category.name));
    let builder = CreateChannel::new(name).kind(ChannelType::Voice).category(category.id).user_limit(99).bitrate(bitrate);
    if let Err(e) = guild.create_channel(app.http(), builder).await {
        tracing::warn!("[{}] ボイスチャンネルを作成できませんでした: {e}", guild_label(app, guild));
    }
}

/// 通話が終了したときの通話ログを送信する
async fn send_call_log(app: &Arc<App>, guild: GuildId, category: &CategoryInfo) -> anyhow::Result<()> {
    tracing::info!("Category: {}", category.name);
    tracing::info!("Size: {}", category.channels.len());
    // General-2 チャンネルの作成日時を通話の開始時刻とする
    let Some(second) = category.channels.get(1) else { return Ok(()) };
    let time = util::local_time(second.created);
    let mut embed = CreateEmbed::new().colour(Colour::new(colors::GREEN));
    if app.config.get_bool("Message-Type.Enable-Simple-Mode", false) {
        embed = embed.author(CreateEmbedAuthor::new(format!("通話時間: {}", util::uptime_text(time))));
        let call_times = app.call_times.list(guild.get());
        for (user, call_time) in &call_times {
            let text = call_time.text();
            if text == "0秒" {
                continue;
            }
            let Some(name) = app.cache().guild(guild).and_then(|g| guildx::effective_name(&g, UserId::new(*user))) else { continue };
            let vanish = app.data.get_bool(&format!("User.{user}.{}.Vanish", guild.get()), false);
            if !vanish {
                embed = embed.description("ユーザーごとの通話時間:").field(name, text, true);
            }
        }
        if !call_times.is_empty() {
            app.call_times.reset_guild(guild.get());
        }
    } else {
        embed = embed.field("通話時間", util::uptime_text(time), true).field("開始時刻", util::clock_text(time), true).field("終了時刻", util::clock_text(chrono::Local::now()), true);
    }
    if app.data.get_bool(&format!("Server.{}.NoSendLogTimeLog", guild.get()), false) {
        return Ok(());
    }
    // general チャンネルがあればそこへ、なければテキストチャンネルカテゴリの最初のチャンネルへ送信する
    let target = app.cache().guild(guild).and_then(|g| guildx::text_channels_by_name(&g, "general").first().copied().or_else(|| guildx::text_category(&g).and_then(|c| guildx::category_text_channels(&g, c).first().map(|ch| ch.id))));
    if let Some(channel) = target {
        channel.send_message(app.http(), CreateMessage::new().embed(embed)).await?;
    }
    Ok(())
}
