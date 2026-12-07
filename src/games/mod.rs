//! ゲーム (アキネーター / ワードウルフ) と、通話中のゲームに合わせたチャンネル名の管理。

pub mod akinator;
pub mod akinator_client;
pub mod vc_names;
pub mod wordwolf;

pub struct Games {
    pub vc_names: vc_names::VcNames,
    pub wordwolf: wordwolf::WordWolfRegistry,
    pub akinator: akinator::AkinatorManager,
}

impl Games {
    pub fn new() -> Games {
        Games { vc_names: Default::default(), wordwolf: Default::default(), akinator: Default::default() }
    }
}

impl Default for Games {
    fn default() -> Self {
        Self::new()
    }
}
