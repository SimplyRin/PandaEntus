//! 時間・容量の整形、外部コマンドの実行など、細かい共通処理。

use chrono::{DateTime, Datelike, Duration as ChronoDuration, Local, Months, NaiveDateTime, Timelike};
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};
use tokio::process::Command;

pub const BOT_USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/95.0.4638.54 Safari/537.36";

/// 意図して停止 (!shutdown / コンソールの /stop) したときの終了コード。
/// systemd では、RestartPreventExitStatus に設定すると、この終了コードのときだけ再起動されない
pub const STOP_EXIT_CODE: i32 = 100;

/// 経過時間 (年・月・日・時・分・秒)
#[derive(Debug, Default, Clone, Copy)]
pub struct Elapsed {
    pub year: i32,
    pub month: i32,
    pub day: i32,
    pub hour: i32,
    pub minute: i32,
    pub second: i32,
}

fn days_in_month(date: NaiveDateTime) -> i32 {
    let first = date.date().with_day(1).unwrap();
    let next = first.checked_add_months(Months::new(1)).unwrap();
    (next - first).num_days() as i32
}

/// `created` から今までの経過時間をカレンダー上の差で求める (Kotlin 版の getTimeFromDate と同じ計算)
pub fn elapsed_since(created: DateTime<Local>) -> Elapsed {
    let s = created.naive_local();
    let mut t = Local::now().naive_local();
    let mut r = [0i32; 6];
    // 0: 年, 1: 月, 2: 日, 3: 時, 4: 分, 5: 秒
    let get = |d: NaiveDateTime, i: usize| -> i32 {
        match i {
            0 => d.year(),
            1 => d.month0() as i32,
            2 => d.day() as i32,
            3 => d.hour() as i32,
            4 => d.minute() as i32,
            _ => d.second() as i32,
        }
    };
    for i in (0..6).rev() {
        r[i] = get(t, i) - get(s, i);
        if r[i] < 0 && i > 0 {
            t = match i - 1 {
                0 => t.checked_sub_months(Months::new(12)).unwrap_or(t),
                1 => t.checked_sub_months(Months::new(1)).unwrap_or(t),
                2 => t - ChronoDuration::days(1),
                3 => t - ChronoDuration::hours(1),
                _ => t - ChronoDuration::minutes(1),
            };
            let add = match i {
                1 => 11,
                2 => days_in_month(t),
                3 => 23,
                _ => 59,
            };
            r[i] += if i == 2 { add } else { add + 1 };
        }
    }
    Elapsed { year: r[0], month: r[1], day: r[2], hour: r[3], minute: r[4], second: r[5] }
}

/// 「1年2ヶ月3日 4時間5分6秒」形式で、`created` から今までの時間を返す
pub fn uptime_text(created: DateTime<Local>) -> String {
    let t = elapsed_since(created);
    let mut s = String::new();
    if t.year > 0 {
        s += &format!("{}年", t.year);
    }
    if t.month > 0 {
        s += &format!("{}ヶ月", t.month);
    }
    if t.day > 0 {
        s += &format!("{}日 ", t.day);
    }
    if t.hour > 0 {
        s += &format!("{}時間", t.hour);
    }
    if t.minute > 0 {
        s += &format!("{}分", t.minute);
    }
    if t.second > 0 {
        s += &format!("{}秒", t.second);
    }
    if s.trim().is_empty() {
        s += "0秒";
    }
    s
}

/// 0 でなければ ID にする (serenity の ID は 0 を受け付けない)
pub fn channel_id(id: u64) -> Option<serenity::all::ChannelId> {
    (id != 0).then(|| serenity::all::ChannelId::new(id))
}

pub fn user_id(id: u64) -> Option<serenity::all::UserId> {
    (id != 0).then(|| serenity::all::UserId::new(id))
}

pub fn guild_id(id: u64) -> Option<serenity::all::GuildId> {
    (id != 0).then(|| serenity::all::GuildId::new(id))
}

/// serenity の時刻をローカルタイムゾーンの時刻にする
pub fn local_time(time: serenity::all::Timestamp) -> DateTime<Local> {
    DateTime::from_timestamp(time.unix_timestamp(), 0).unwrap_or_default().with_timezone(&Local)
}

/// 「H時M分」
pub fn clock_text(date: DateTime<Local>) -> String {
    format!("{}時{}分", date.hour(), date.minute())
}

/// 「分:秒」(時間は含めない。Kotlin 版と同じ)
pub fn format_millis(millis: u64) -> String {
    let secs = millis / 1000;
    format!("{:02}:{:02}", (secs % 3600) / 60, secs % 60)
}

pub fn format_size(size: f64) -> String {
    let k = size / 1024.0;
    let m = k / 1024.0;
    let g = m / 1024.0;
    let t = g / 1024.0;
    if t > 1.0 {
        format!("{t:.2} TB")
    } else if g > 1.0 {
        format!("{g:.2} GB")
    } else if m > 1.0 {
        format!("{m:.2} MB")
    } else if k > 1.0 {
        format!("{k:.2} KB")
    } else {
        format!("{size:.2} Bytes")
    }
}

/// 「分:秒」または「分：秒」を秒に直す
pub fn mmss_to_seconds(time: &str) -> Option<i64> {
    let parts: Vec<&str> = if time.contains(':') { time.split(':').collect() } else { time.split('：').collect() };
    let mm: i64 = parts.first()?.trim().parse().ok()?;
    let ss: i64 = parts.get(1)?.trim().parse().ok()?;
    Some(mm * 60 + ss)
}

/// メンション (`<@123>` / `<@!123>`) や ID の文字列から、数値の ID を取り出す
pub fn parse_user_id(text: &str) -> Option<u64> {
    let cleaned: String = text.replace(['<', '>', '@', '!'], "");
    cleaned.trim().parse().ok()
}

/// ユーザーが入力した URL が domain (またはそのサブドメイン) の https の URL であれば、その URL を返す。
pub fn safe_url(text: &str, domain: &str) -> Option<String> {
    let parsed = url::Url::parse(text.trim()).ok()?;
    if !parsed.scheme().eq_ignore_ascii_case("https") || !parsed.username().is_empty() || parsed.password().is_some() {
        return None;
    }
    let host = parsed.host_str()?.to_lowercase();
    if host != domain && !host.ends_with(&format!(".{domain}")) {
        return None;
    }
    Some(parsed.to_string())
}

pub fn short_id() -> String {
    uuid::Uuid::new_v4().to_string().split('-').next().unwrap_or("").to_string()
}

/// 実行ファイルの名前 (Windows では .exe を付ける)
pub fn executable(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    }
}

/// 環境変数 PATH から実行ファイルを探す
pub fn find_on_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    let file = executable(name);
    std::env::split_paths(&path).map(|dir| dir.join(&file)).find(|p| p.is_file())
}

/// 外部コマンドの実行結果
pub struct ProcessResult {
    pub exit_code: i32,
    pub stdout: Vec<String>,
    pub stderr: String,
    pub timed_out: bool,
}

impl ProcessResult {
    pub fn success(&self) -> bool {
        !self.timed_out && self.exit_code == 0
    }

    pub fn describe_failure(&self) -> String {
        if self.timed_out {
            return "時間切れ".to_string();
        }
        let tail: String = {
            let t = self.stderr.trim();
            let chars: Vec<char> = t.chars().collect();
            chars[chars.len().saturating_sub(500)..].iter().collect()
        };
        format!("終了コード {} {}", self.exit_code, tail)
    }
}

const MAX_STDOUT_LINES: usize = 2000;
const MAX_STDERR_CHARS: usize = 4000;

/// 外部コマンドを実行して、出力を受け取る。シェルは通さず、引数の配列のまま渡す。
/// 起動できなかったときは None。`timeout` を過ぎたら強制終了する。
pub async fn run_process(command: &[String], timeout: Duration) -> Option<ProcessResult> {
    let (program, args) = command.split_first()?;
    let mut child = match Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            tracing::warn!("[Process] 起動できませんでした: {program} ({e})");
            return None;
        }
    };
    let stdout = child.stdout.take()?;
    let mut stderr = child.stderr.take()?;
    let out_task = tokio::spawn(async move {
        let mut lines = Vec::new();
        let mut reader = BufReader::new(stdout).lines();
        while let Ok(Some(line)) = reader.next_line().await {
            if lines.len() < MAX_STDOUT_LINES {
                lines.push(line);
            }
        }
        lines
    });
    let err_task = tokio::spawn(async move {
        let mut text = String::new();
        let mut buffer = Vec::new();
        let _ = stderr.read_to_end(&mut buffer).await;
        text.push_str(&String::from_utf8_lossy(&buffer));
        if text.chars().count() > MAX_STDERR_CHARS {
            text = text.chars().take(MAX_STDERR_CHARS).collect();
        }
        text
    });
    let (exit_code, timed_out) = match tokio::time::timeout(timeout, child.wait()).await {
        Ok(Ok(status)) => (status.code().unwrap_or(-1), false),
        Ok(Err(_)) => (-1, false),
        Err(_) => {
            let _ = child.kill().await;
            (-1, true)
        }
    };
    let stdout = out_task.await.unwrap_or_default();
    let stderr = err_task.await.unwrap_or_default();
    Some(ProcessResult { exit_code, stdout, stderr, timed_out })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_format() {
        assert_eq!(format_size(512.0), "512.00 Bytes");
        assert_eq!(format_size(1536.0), "1.50 KB");
        assert_eq!(format_size(5.0 * 1024.0 * 1024.0), "5.00 MB");
    }

    #[test]
    fn millis_format() {
        assert_eq!(format_millis(65_000), "01:05");
        assert_eq!(format_millis(0), "00:00");
    }

    #[test]
    fn mmss() {
        assert_eq!(mmss_to_seconds("3:30"), Some(210));
        assert_eq!(mmss_to_seconds("3：30"), Some(210));
        assert_eq!(mmss_to_seconds("abc"), None);
    }

    #[test]
    fn user_id() {
        assert_eq!(parse_user_id("<@!123>"), Some(123));
        assert_eq!(parse_user_id("<@456>"), Some(456));
        assert_eq!(parse_user_id("789"), Some(789));
        assert_eq!(parse_user_id("abc"), None);
    }

    #[test]
    fn safe_urls() {
        assert!(safe_url("https://vt.tiktok.com/abc/", "tiktok.com").is_some());
        assert!(safe_url("https://evil.com/tiktok.com", "tiktok.com").is_none());
        assert!(safe_url("http://vt.tiktok.com/abc", "tiktok.com").is_none());
        assert!(safe_url("https://user@vt.tiktok.com/abc", "tiktok.com").is_none());
        assert!(safe_url("https://faketiktok.com/abc", "tiktok.com").is_none());
    }
}

/// Java の java.awt.Color の定義済みの色 (Kotlin 版と同じ色にするため)
pub mod colors {
    pub const RED: u32 = 0xFF0000;
    pub const GREEN: u32 = 0x00FF00;
    pub const ORANGE: u32 = 0xFFC800;
    pub const YELLOW: u32 = 0xFFFF00;
    pub const CYAN: u32 = 0x00FFFF;
    pub const GRAY: u32 = 0x808080;
    pub const WHITE: u32 = 0xFFFFFF;
}
