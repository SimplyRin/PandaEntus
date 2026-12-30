//! 通話しているユーザーが遊んでいるゲームに合わせて、ボイスチャンネルの名前を変える。
//!
//! チャンネルごとに、遊んでいる人数が一番多いゲーム (2 人以上) の名前にする。ゲームが複数あるときは先頭に「？」を付ける。
//! 誰も遊んでいなければ、`!defaultchannelname` で設定した名前に戻す。

use crate::app::App;
use dashmap::DashMap;
use serenity::all::*;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Default)]
pub struct VcNames {
    /// "チャンネル ID,メンバー ID" -> プレイ中のゲーム
    map: DashMap<String, Vec<String>>,
    /// (サーバー ID, メンバー ID) -> 参加しているチャンネル
    pub joined_channel: DashMap<(u64, u64), u64>,
}

impl VcNames {
    pub async fn update(&self, app: &Arc<App>, guild: GuildId, member: UserId, last_game: Option<Vec<String>>) {
        let Some(channel_id) = self.joined_channel.get(&(guild.get(), member.get())).map(|c| *c) else { return };
        let Some(default_name) = app.data.get_string(&format!("DefaultChannelName.{channel_id}.Default")) else { return };
        let channel_id = ChannelId::new(channel_id);
        let Some((channel_name, size)) = app.cache().guild(guild).and_then(|g| g.channels.get(&channel_id).map(|c| (c.name.clone(), crate::utils::guildx::members_in(&g, channel_id).len()))) else {
            return;
        };
        let key = format!("{channel_id},{member}");
        match last_game {
            Some(games) => {
                self.map.insert(key, games);
            }
            None => {
                self.map.remove(&key);
            }
        }
        // ゲーム名 -> プレイ人数
        let prefix = format!("{channel_id},");
        let mut games: HashMap<String, u32> = HashMap::new();
        for entry in self.map.iter() {
            if entry.key().starts_with(&prefix) {
                for game in entry.value() {
                    *games.entry(game.clone()).or_insert(0) += 1;
                }
            }
        }
        let mut sorted: Vec<(String, u32)> = games.into_iter().collect();
        sorted.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        let new_name = match sorted.first() {
            Some((name, count)) if size > 0 && *count >= 2 => format!("{}{}", if sorted.len() == 1 { "" } else { "？" }, name),
            _ => default_name,
        };
        if channel_name != new_name {
            if let Err(e) = channel_id.edit(app.http(), EditChannel::new().name(new_name)).await {
                tracing::warn!("[VcNames] チャンネル名を変更できませんでした: {e}");
            }
        }
    }
}
