//! ゲーム (アキネーター / ワードウルフ)。

pub mod akinator;
pub mod wordwolf;

use crate::command::Command;
use std::sync::Arc;

pub struct Games {
    pub wordwolf: wordwolf::WordWolfRegistry,
    pub akinator: akinator::AkinatorManager,
}

impl Games {
    pub fn new() -> Games {
        Games { wordwolf: Default::default(), akinator: Default::default() }
    }
}

impl Default for Games {
    fn default() -> Self {
        Self::new()
    }
}

pub fn commands() -> Vec<Arc<dyn Command>> {
    vec![Arc::new(akinator::Akinator), Arc::new(wordwolf::WordWolf)]
}
