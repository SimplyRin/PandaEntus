//! 画像・動画を扱うコマンド (textgen / OCR / TikTok / Instagram)。

pub mod imagecolor;

use crate::command::Command;
use std::sync::Arc;

mod instagram;
mod ocr;
mod textgen;
mod tiktok;

pub fn commands() -> Vec<Arc<dyn Command>> {
    vec![
        Arc::new(textgen::TextGen),
        Arc::new(ocr::Ocr),
        Arc::new(tiktok::TikTok),
        Arc::new(instagram::InstaReel),
    ]
}
