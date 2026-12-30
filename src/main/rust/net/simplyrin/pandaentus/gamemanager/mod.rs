//! ゲーム (アキネーター / ワードウルフ)。

pub mod akinator_client;
pub mod akinator_manager;
pub mod voice_channel_name_manager;
pub mod wordwolf;

pub struct Games {
    pub wordwolf: wordwolf::WordWolfRegistry,
    pub akinator: akinator_manager::AkinatorManager,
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
