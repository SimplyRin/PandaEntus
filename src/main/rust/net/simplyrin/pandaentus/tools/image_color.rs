//! 画像で一番多く使われている色 (灰色を除く) を求める。

use std::collections::HashMap;

pub struct ImageColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl ImageColor {
    pub fn as_u32(&self) -> u32 {
        ((self.r as u32) << 16) | ((self.g as u32) << 8) | self.b as u32
    }
}

fn is_gray(r: i32, g: i32, b: i32) -> bool {
    let tolerance = 10;
    let rg = r - g;
    let rb = r - b;
    if (rg > tolerance || rg < -tolerance) && (rb > tolerance || rb < -tolerance) {
        return false;
    }
    true
}

/// 画像のデータから色を求める。求められなければ None
pub fn from_bytes(bytes: &[u8]) -> Option<ImageColor> {
    let image = image::load_from_memory(bytes).ok()?.to_rgb8();
    let mut counts: HashMap<(u8, u8, u8), u32> = HashMap::new();
    for pixel in image.pixels() {
        let [r, g, b] = pixel.0;
        if !is_gray(r as i32, g as i32, b as i32) {
            *counts.entry((r, g, b)).or_insert(0) += 1;
        }
    }
    let mut sorted: Vec<((u8, u8, u8), u32)> = counts.into_iter().collect();
    // 出現回数が多い順に、赤成分の 16 進表記が数字のみの色を探す (Kotlin 版と同じ条件)
    sorted.sort_by(|a, b| b.1.cmp(&a.1).then(b.0.cmp(&a.0)));
    for ((r, g, b), _) in sorted {
        if format!("{r:x}").parse::<i32>().is_ok() {
            return Some(ImageColor { r, g, b });
        }
    }
    None
}

pub async fn from_url(client: &reqwest::Client, url: &str) -> Option<ImageColor> {
    let bytes = client.get(url).header("user-agent", crate::utils::util::BOT_USER_AGENT).send().await.ok()?.bytes().await.ok()?;
    tokio::task::spawn_blocking(move || from_bytes(&bytes)).await.ok()?
}
