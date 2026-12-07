//! ログの出力。標準出力と logs/ のログファイルに、[RinStream-rs](https://github.com/SimplyRin/RinStream-rs) で出力する。

use chrono::{Datelike, Local};
use rinstream::{Logger, RinStream};
use std::io::IsTerminal;

const WEEKDAYS: [&str; 7] = ["月", "火", "水", "木", "金", "土", "日"];
const DEFAULT_FILTER: &str = "info,serenity=warn,songbird=warn,tracing::span=warn,symphonia=warn,rustls=warn,hyper=warn,reqwest=warn,h2=warn";

fn timestamp() -> String {
    let now = Local::now();
    format!("{} ({}) {}", now.format("%Y/%m/%d"), WEEKDAYS[now.weekday().num_days_from_monday() as usize], now.format("%H:%M:%S"))
}

pub fn init() -> Logger {
    RinStream::new()
        .color(std::io::stdout().is_terminal())
        .save_log(true)
        .prefix_with(timestamp)
        .filter(DEFAULT_FILTER)
        .init()
        .expect("ログの出力を開始できませんでした")
}
