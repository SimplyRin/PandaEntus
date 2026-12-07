//! ゲームのプレイ時間の記録 (`!played`)。

mod tracker;

pub use tracker::*;

use crate::command::Command;
use std::sync::Arc;

mod played;

pub fn commands() -> Vec<Arc<dyn Command>> {
    vec![
        Arc::new(played::Played),
    ]
}
