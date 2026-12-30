//! Bot オーナー専用のコマンド。

use crate::classes::base_command::Command;
use serenity::all::*;
use std::sync::Arc;

mod add_command;
mod calc_command;
mod disk_command;
mod emojis_command;
mod free_command;
mod outen_master_command;
mod restart_command;
mod send_chat_command;
mod set_game_command;
mod shutdown_command;
mod update_command;

pub fn commands() -> Vec<Arc<dyn Command>> {
    vec![
        Arc::new(add_command::Add),
        Arc::new(send_chat_command::SendChat),
        Arc::new(disk_command::Disk),
        Arc::new(free_command::Free),
        Arc::new(set_game_command::SetGame),
        Arc::new(calc_command::Calc),
        Arc::new(emojis_command::Emojis),
        Arc::new(outen_master_command::OutenMaster),
        Arc::new(restart_command::Restart),
        Arc::new(shutdown_command::Shutdown),
        Arc::new(update_command::Update),
    ]
}

fn c(color: u32) -> Colour {
    Colour::new(color)
}

fn embed(color: u32, text: impl Into<String>) -> CreateEmbed {
    CreateEmbed::new().colour(c(color)).description(text)
}
