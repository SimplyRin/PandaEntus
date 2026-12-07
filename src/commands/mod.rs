//! コマンド一覧。

mod admin;
mod general;
mod media;
mod minigame;
mod music;
mod owner;

pub use admin::update_send_permission;

use crate::command::Command;
use std::sync::Arc;

pub fn all() -> Vec<Arc<dyn Command>> {
    let mut commands: Vec<Arc<dyn Command>> = Vec::new();
    commands.extend(general::commands());
    commands.extend(media::commands());
    commands.extend(music::commands());
    commands.extend(minigame::commands());
    commands.extend(owner::commands());
    commands.extend(admin::commands());
    commands
}
