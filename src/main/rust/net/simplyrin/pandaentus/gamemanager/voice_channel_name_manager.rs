//! 通話しているユーザーが遊んでいるゲームに合わせて、ボイスチャンネルの名前を変える。
//!
//! チャンネルごとに、遊んでいる人数が一番多いゲーム (2 人以上) の名前にする。ゲームが複数あるときは先頭に「？」を付ける。
//! 誰も遊んでいなければ、`!defaultchannelname` で設定した名前に戻す。

use crate::app::App;
use dashmap::DashMap;
use serenity::all::*;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

#[derive(Default)]
pub struct VcNames {
    /// "チャンネル ID,メンバー ID" -> プレイ中のゲーム
    map: DashMap<String, Vec<String>>,
    /// (サーバー ID, メンバー ID) -> 参加しているチャンネル
    pub joined_channel: DashMap<(u64, u64), u64>,
    renames: Renames,
}

/// 変更待ちのチャンネル名。変更中のチャンネルだけが入っていて、値は次に変更する名前
#[derive(Default)]
struct Renames(parking_lot::Mutex<HashMap<ChannelId, Option<String>>>);

impl Renames {
    /// 変更を予約する。新しく変更の処理を始める必要があれば true
    fn request(&self, channel: ChannelId, current: &str, name: String) -> bool {
        let mut map = self.0.lock();
        if let Some(pending) = map.get_mut(&channel) {
            *pending = Some(name);
            return false;
        }
        if current == name {
            return false;
        }
        map.insert(channel, Some(name));
        true
    }

    /// 次に変更する名前。なければ、変更の処理を終わりにする
    fn next(&self, channel: ChannelId) -> Option<String> {
        let mut map = self.0.lock();
        let name = map.get_mut(&channel).and_then(Option::take);
        if name.is_none() {
            map.remove(&channel);
        }
        name
    }

    /// 変更できなかった名前を戻す。待っている間に新しい名前が予約されていれば、そちらを優先する
    fn retry(&self, channel: ChannelId, name: String) {
        if let Some(pending) = self.0.lock().get_mut(&channel) {
            pending.get_or_insert(name);
        }
    }
}

enum RenameResult {
    Done,
    /// この時間が過ぎるまで変更できない
    RateLimited(Duration),
}

/// チャンネル名の変更は 10 分に 2 回までに制限されている。serenity で変更すると、同じチャンネルの削除なども
/// 制限が終わるまで待たされるので、直接送信する
async fn rename(app: &App, channel: ChannelId, name: &str) -> anyhow::Result<RenameResult> {
    let response = app
        .http_client
        .patch(format!("https://discord.com/api/v10/channels/{}", channel.get()))
        .header("Authorization", format!("Bot {}", app.token))
        .timeout(Duration::from_secs(30))
        .json(&serde_json::json!({ "name": name }))
        .send()
        .await?;
    let status = response.status();
    if status.as_u16() == 429 {
        let seconds = response.headers().get("retry-after").and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<f64>().ok()).unwrap_or(60.0);
        return Ok(RenameResult::RateLimited(Duration::from_secs_f64(seconds.clamp(1.0, 3600.0))));
    }
    anyhow::ensure!(status.is_success(), "HTTP {}", status.as_u16());
    Ok(RenameResult::Done)
}

async fn run_renames(app: Arc<App>, channel: ChannelId, mut current: String) {
    let renames = &app.vc_names.renames;
    while let Some(name) = renames.next(channel) {
        if name == current {
            continue;
        }
        match rename(&app, channel, &name).await {
            Ok(RenameResult::Done) => current = name,
            Ok(RenameResult::RateLimited(wait)) => {
                tokio::time::sleep(wait).await;
                renames.retry(channel, name);
            }
            Err(e) => tracing::warn!("[VcNames] チャンネル名を変更できませんでした: {e:#}"),
        }
    }
}

impl VcNames {
    /// チャンネル名の変更は別のタスクで行い、完了を待たない
    pub fn update(&self, app: &Arc<App>, guild: GuildId, member: UserId, last_game: Option<Vec<String>>) {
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
        if self.renames.request(channel_id, &channel_name, new_name) {
            tokio::spawn(run_renames(app.clone(), channel_id, channel_name));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latest_name_wins() {
        let renames = Renames::default();
        let channel = ChannelId::new(1);
        assert!(!renames.request(channel, "a", "a".into()));
        assert!(renames.request(channel, "a", "b".into()));
        assert_eq!(renames.next(channel).as_deref(), Some("b"));
        // 変更中に届いた名前は、古い名前のやり直しより優先する
        assert!(!renames.request(channel, "a", "c".into()));
        renames.retry(channel, "b".into());
        assert_eq!(renames.next(channel).as_deref(), Some("c"));
        renames.retry(channel, "c".into());
        assert_eq!(renames.next(channel).as_deref(), Some("c"));
        assert_eq!(renames.next(channel), None);
        assert!(renames.request(channel, "c", "a".into()));
    }
}
