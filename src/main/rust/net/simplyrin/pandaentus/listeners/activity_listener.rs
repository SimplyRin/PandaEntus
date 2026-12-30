//! プレイ中のゲームの記録 (`!played`)。
//!
//! 1 分ごとに、プレイ中のゲームの記録を 1 分進める。記録するのは、`!played enable` したユーザーだけ。

use crate::app::App;
use crate::utils::guildx;
use serenity::all::*;
use std::sync::Arc;
use std::time::Duration;

/// YAML のパス区切りと衝突しないよう、ゲーム名の "." を置き換える文字 (ONE DOT LEADER)
const DOT_REPLACEMENT: char = '\u{2024}';

/// ゲーム名を activity.yml のキーとして使える形に変換する
pub fn encode_game_key(name: &str) -> String {
    name.replace('.', &DOT_REPLACEMENT.to_string())
}

/// activity.yml のキーをゲーム名に戻す
pub fn decode_game_key(key: &str) -> String {
    key.replace(DOT_REPLACEMENT, ".")
}

/// プレイ時間の記録対象にするアクティビティ (ゲームのみ。Spotify やカスタムステータスなどは対象外)
fn playing(activities: &[Activity]) -> Vec<String> {
    let mut games: Vec<String> = Vec::new();
    for activity in activities {
        if activity.kind == ActivityType::Playing && !games.contains(&activity.name) {
            games.push(activity.name.clone());
        }
    }
    games
}

fn key(guild: GuildId, user: UserId) -> String {
    format!("{}-{}", guild.get(), user.get())
}

/// サーバーのメンバーが現在プレイ中のゲームを取り込む (起動時、サーバーに参加したとき)
pub fn sync_guild(app: &App, guild: &Guild) {
    for (user, presence) in &guild.presences {
        if guildx::is_bot(guild, *user) {
            continue;
        }
        set_games(app, guild.id, *user, playing(&presence.activities));
    }
}

fn set_games(app: &App, guild: GuildId, user: UserId, games: Vec<String>) {
    if games.is_empty() {
        app.activity_games.remove(&key(guild, user));
    } else {
        app.activity_games.insert(key(guild, user), games);
    }
}

pub fn on_presence_update(app: &App, presence: &Presence) {
    let Some(guild) = presence.guild_id else { return };
    let user = presence.user.id;
    if presence.user.bot == Some(true) {
        return;
    }
    let games = playing(&presence.activities);
    tracing::debug!("[ActivityListener] {}@{}: {:?}", user.get(), guild.get(), games);
    set_games(app, guild, user, games);
}

/// プレイ中のゲームの記録を 1 分進める
fn record_played_minutes(app: &App) {
    let mut changed = false;
    let entries: Vec<(String, Vec<String>)> = app.activity_games.iter().map(|e| (e.key().clone(), e.value().clone())).collect();
    for (id, _) in entries {
        let Some((guild_id, user_id)) = id.split_once('-') else { continue };
        let (Ok(guild), Ok(user)) = (guild_id.parse::<u64>(), user_id.parse::<u64>()) else { continue };
        // 終了イベントを取りこぼしても加算され続けないよう、現在のプレゼンスと照合する
        let current = app.cache().guild(GuildId::new(guild)).and_then(|g| {
            if !g.members.contains_key(&UserId::new(user)) {
                return None;
            }
            Some(g.presences.get(&UserId::new(user)).map(|p| playing(&p.activities)).unwrap_or_default())
        });
        let Some(current) = current else {
            app.activity_games.remove(&id);
            continue;
        };
        app.activity_games.insert(id.clone(), current.clone());
        if !app.data.get_bool(&format!("Guild.{guild_id}.{user_id}.IsEnabledActivity"), false) {
            continue;
        }
        for game in &current {
            let config_key = format!("Guild.{guild_id}.{user_id}.Game.{}", encode_game_key(game));
            let minutes = app.activity.get_i64(&config_key, 0);
            app.activity.set(&config_key, minutes + 1);
            changed = true;
        }
    }
    if changed {
        app.activity.save_if_dirty();
    }
}

pub fn start_recorder(app: Arc<App>) {
    tokio::spawn(async move {
        loop {
            record_played_minutes(&app);
            tokio::time::sleep(Duration::from_secs(60)).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_key_roundtrip() {
        let encoded = encode_game_key("Ver.1.0 Game");
        assert!(!encoded.contains('.'));
        assert_eq!(decode_game_key(&encoded), "Ver.1.0 Game");
    }
}
