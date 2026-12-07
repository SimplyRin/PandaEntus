//! Bot オーナー専用のコマンド。

use crate::command::Command;
use serenity::all::*;
use std::sync::Arc;

mod add;
mod calc;
mod disk;
mod emojis;
mod free;
mod outen_master;
mod restart;
mod send_chat;
mod set_game;
mod shutdown;
mod update;

pub fn commands() -> Vec<Arc<dyn Command>> {
    vec![
        Arc::new(add::Add),
        Arc::new(send_chat::SendChat),
        Arc::new(disk::Disk),
        Arc::new(free::Free),
        Arc::new(set_game::SetGame),
        Arc::new(calc::Calc),
        Arc::new(emojis::Emojis),
        Arc::new(outen_master::OutenMaster),
        Arc::new(restart::Restart),
        Arc::new(shutdown::Shutdown),
        Arc::new(update::Update),
    ]
}

fn c(color: u32) -> Colour {
    Colour::new(color)
}

fn embed(color: u32, text: impl Into<String>) -> CreateEmbed {
    CreateEmbed::new().colour(c(color)).description(text)
}
