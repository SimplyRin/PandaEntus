//! 通話の管理 (自動チャンネル管理・通話ログ・通話時間) と、そのコマンド。

pub mod events;
pub mod names;
pub mod time;

pub use voice_only_chat::update_send_permission;

use crate::command::Command;
use crate::ctx::Ctx;
use serenity::all::*;
use std::sync::Arc;

mod add_vc;
mod channel_management;
mod default_channel_name;
mod init;
mod uptime;
mod vanish;
mod voice_only_chat;
mod voice_text_channel;
mod voice_time_log;

pub fn commands() -> Vec<Arc<dyn Command>> {
    vec![
        Arc::new(vanish::Vanish),
        Arc::new(uptime::Uptime),
        Arc::new(add_vc::AddVc),
        Arc::new(channel_management::ChannelManagement),
        Arc::new(default_channel_name::DefaultChannelName),
        Arc::new(init::Init),
        Arc::new(voice_only_chat::VoiceOnlyChat),
        Arc::new(voice_text_channel::VoiceTextChannel),
        Arc::new(voice_time_log::VoiceTimeLog),
    ]
}

fn embed(color: u32, text: impl Into<String>) -> CreateEmbed {
    CreateEmbed::new().colour(Colour::new(color)).description(text)
}

/// 設定の true/false を入れ替えて、新しい値を返す
fn toggle(ctx: &Ctx, path: &str) -> bool {
    let value = !ctx.app.data.get_bool(path, false);
    ctx.app.data.set(path, value);
    ctx.app.data.save_if_dirty();
    value
}
