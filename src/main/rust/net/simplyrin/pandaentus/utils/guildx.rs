//! キャッシュ上のサーバー情報を調べる関数。
//!
//! serenity のキャッシュの参照は `await` をまたいで持てないので、ここで必要な値だけ取り出して返す。

use serenity::all::*;

pub fn bot_id(cache: &Cache) -> UserId {
    cache.current_user().id
}

/// ユーザーが参加しているボイスチャンネル
pub fn voice_channel_of(cache: &Cache, guild: GuildId, user: UserId) -> Option<ChannelId> {
    cache.guild(guild)?.voice_states.get(&user)?.channel_id
}

pub fn is_bot(guild: &Guild, user: UserId) -> bool {
    guild.members.get(&user).map(|m| m.user.bot).unwrap_or_else(|| guild.voice_states.get(&user).and_then(|v| v.member.as_ref()).map(|m| m.user.bot).unwrap_or(false))
}

/// ボイスチャンネルに参加しているユーザー
pub fn members_in(guild: &Guild, channel: ChannelId) -> Vec<UserId> {
    guild.voice_states.values().filter(|v| v.channel_id == Some(channel)).map(|v| v.user_id).collect()
}

/// ボイスチャンネルに Bot 以外のユーザーがいるか
pub fn has_humans(guild: &Guild, channel: ChannelId) -> bool {
    members_in(guild, channel).into_iter().any(|u| !is_bot(guild, u))
}

pub fn effective_name(guild: &Guild, user: UserId) -> Option<String> {
    guild.members.get(&user).map(|m| m.display_name().to_string())
}

/// カテゴリを名前 (大文字小文字は区別しない) で探す
pub fn category_by_name(guild: &Guild, name: &str) -> Option<ChannelId> {
    let mut categories: Vec<&GuildChannel> = guild.channels.values().filter(|c| c.kind == ChannelType::Category && c.name.eq_ignore_ascii_case(name)).collect();
    categories.sort_by_key(|c| (c.position, c.id));
    categories.first().map(|c| c.id)
}

pub fn voice_category(guild: &Guild) -> Option<ChannelId> {
    category_by_name(guild, "Voice Channels").or_else(|| category_by_name(guild, "ボイスチャンネル"))
}

pub fn text_category(guild: &Guild) -> Option<ChannelId> {
    category_by_name(guild, "Text Channels").or_else(|| category_by_name(guild, "テキストチャンネル"))
}

/// 「ボイスチャンネル」カテゴリなら「一般」、それ以外は「General」
pub fn voice_channel_base_name(category_name: &str) -> &'static str {
    if category_name == "ボイスチャンネル" {
        "一般"
    } else {
        "General"
    }
}

/// カテゴリの中のボイスチャンネル (並び順)
pub fn category_voice_channels(guild: &Guild, category: ChannelId) -> Vec<&GuildChannel> {
    let mut list: Vec<&GuildChannel> = guild.channels.values().filter(|c| c.kind == ChannelType::Voice && c.parent_id == Some(category)).collect();
    list.sort_by_key(|c| (c.position, c.id));
    list
}

pub fn category_text_channels(guild: &Guild, category: ChannelId) -> Vec<&GuildChannel> {
    let mut list: Vec<&GuildChannel> = guild.channels.values().filter(|c| c.kind == ChannelType::Text && c.parent_id == Some(category)).collect();
    list.sort_by_key(|c| (c.position, c.id));
    list
}

pub fn text_channels_by_name(guild: &Guild, name: &str) -> Vec<ChannelId> {
    let mut list: Vec<&GuildChannel> = guild.channels.values().filter(|c| c.kind == ChannelType::Text && c.name.eq_ignore_ascii_case(name)).collect();
    list.sort_by_key(|c| (c.position, c.id));
    list.into_iter().map(|c| c.id).collect()
}

/// ブーストレベルごとのビットレートの上限
pub fn max_bitrate(guild: &Guild) -> u32 {
    match guild.premium_tier {
        PremiumTier::Tier1 => 128_000,
        PremiumTier::Tier2 => 256_000,
        PremiumTier::Tier3 => 384_000,
        _ => 96_000,
    }
}

/// Bot が channel でその権限を持っているか
pub fn self_has_permission(guild: &Guild, bot: UserId, channel: ChannelId, permission: Permissions) -> bool {
    let Some(member) = guild.members.get(&bot) else { return false };
    let Some(ch) = guild.channels.get(&channel) else { return false };
    guild.user_permissions_in(ch, member).contains(permission)
}

/// ユーザーが channel でその権限を持っているか (サーバーの所有者は常に true)
pub fn user_has_permission(guild: &Guild, user: UserId, channel: ChannelId, permission: Permissions) -> bool {
    if guild.owner_id == user {
        return true;
    }
    let Some(member) = guild.members.get(&user) else { return false };
    match guild.channels.get(&channel) {
        Some(ch) => guild.user_permissions_in(ch, member).contains(permission),
        None => {
            // スレッドなどは、親チャンネルを使えないので、ロールの権限だけで判断する
            let everyone = guild.roles.get(&RoleId::new(guild.id.get()));
            let mut perms = everyone.map(|r| r.permissions).unwrap_or_default();
            for role in &member.roles {
                if let Some(r) = guild.roles.get(role) {
                    perms |= r.permissions;
                }
            }
            perms.contains(Permissions::ADMINISTRATOR) || perms.contains(permission)
        }
    }
}
