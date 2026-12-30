//! コマンド。

pub mod botowner;
pub mod minigame;
pub mod serveradmin;
pub mod youtube;

pub mod amazon_url_command;
pub mod dab_command;
pub mod dict_command;
pub mod hv_command;
pub mod icon_command;
pub mod insta_reel_command;
pub mod kv_command;
pub mod ocr_command;
pub mod ojichat_command;
pub mod outen_command;
pub mod played_command;
pub mod poll_command;
pub mod profile_command;
pub mod ps_command;
pub mod same_command;
pub mod server_command;
pub mod text_gen_command;
pub mod tik_tok_command;
pub mod uptime_command;
pub mod vanish_command;
pub mod version_command;
pub mod version_legacy_command;
pub mod yoshi_command;

use crate::classes::base_command::Command;
use chrono::{DateTime, Local};
use serenity::all::*;
use std::sync::Arc;

/// 全てのコマンド
pub fn all() -> Vec<Arc<dyn Command>> {
    let mut commands: Vec<Arc<dyn Command>> = vec![
        Arc::new(same_command::Same),
        Arc::new(yoshi_command::Yoshi),
        Arc::new(dab_command::Dab),
        Arc::new(outen_command::Outen),
        Arc::new(amazon_url_command::AmazonUrl),
        Arc::new(ojichat_command::Ojichat),
        Arc::new(server_command::Server),
        Arc::new(profile_command::Profile),
        Arc::new(icon_command::Icon),
        Arc::new(version_legacy_command::VersionLegacy),
        Arc::new(version_command::Version),
    ];
    commands.extend(poll_command::commands());
    commands.extend([
        Arc::new(text_gen_command::TextGen) as Arc<dyn Command>,
        Arc::new(ocr_command::Ocr),
        Arc::new(tik_tok_command::TikTok),
        Arc::new(insta_reel_command::InstaReel),
    ]);
    commands.extend(youtube::commands());
    commands.extend([
        Arc::new(hv_command::Hv) as Arc<dyn Command>,
        Arc::new(kv_command::Kv),
        Arc::new(ps_command::Ps),
        Arc::new(dict_command::Dict),
        Arc::new(minigame::akinator_command::Akinator),
        Arc::new(minigame::word_wolf_command::WordWolf),
        Arc::new(played_command::Played),
        Arc::new(vanish_command::Vanish),
        Arc::new(uptime_command::Uptime),
        Arc::new(serveradmin::add_voice_channel_command::AddVc),
        Arc::new(serveradmin::channel_management_command::ChannelManagement),
        Arc::new(serveradmin::default_channel_name_command::DefaultChannelName),
        Arc::new(serveradmin::init_command::Init),
        Arc::new(serveradmin::voice_only_chat_command::VoiceOnlyChat),
        Arc::new(serveradmin::voice_text_channel_command::VoiceTextChannel),
        Arc::new(serveradmin::voice_time_log_command::VoiceTimeLog),
    ]);
    commands.extend(botowner::commands());
    commands
}

/// `yyyy/MM/dd` (ローカルタイムゾーン)
fn date_text(time: Timestamp) -> String {
    let local: DateTime<Local> = DateTime::from_timestamp(time.unix_timestamp(), 0).unwrap_or_default().with_timezone(&Local);
    local.format("%Y/%m/%d").to_string()
}

/// サーバー (OS) が起動してからの時間
pub fn system_uptime_text() -> String {
    let seconds = sysinfo::System::uptime();
    let days = seconds / 86400;
    let hours = seconds % 86400 / 3600;
    let minutes = seconds % 3600 / 60;
    let mut parts = Vec::new();
    if days > 0 {
        parts.push(format!("{days}日"));
    }
    if hours > 0 {
        parts.push(format!("{hours}時間"));
    }
    parts.push(format!("{minutes}分"));
    parts.join(" ")
}
