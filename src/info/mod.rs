//! サーバーやアカウント、Bot の情報を表示するコマンド。

use crate::command::Command;
use chrono::{DateTime, Local};
use serenity::all::*;
use std::sync::Arc;

mod icon;
mod profile;
mod server;
mod version;
mod version_legacy;

pub fn commands() -> Vec<Arc<dyn Command>> {
    vec![
        Arc::new(server::Server),
        Arc::new(profile::Profile),
        Arc::new(icon::Icon),
        Arc::new(version_legacy::VersionLegacy),
        Arc::new(version::Version),
    ]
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
