//! 標準出力と logs/ のログファイルへ同時に出力する (Kotlin 版の RinStream 相当)。
//!
//! - 行頭に `yyyy/MM/dd (曜) HH:mm:ss` を付ける
//! - `logs/yyyy-MM-dd-N.log` に保存する
//! - 起動時に、古いログを gzip で圧縮する

use anyhow::Result;
use chrono::{Datelike, Local};
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use tracing_subscriber::fmt::format::Writer;
use tracing_subscriber::fmt::time::FormatTime;
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::EnvFilter;

const WEEKDAYS: [&str; 7] = ["月", "火", "水", "木", "金", "土", "日"];

struct JpTime;

impl FormatTime for JpTime {
    fn format_time(&self, w: &mut Writer<'_>) -> std::fmt::Result {
        let now = Local::now();
        let weekday = WEEKDAYS[now.weekday().num_days_from_monday() as usize];
        write!(w, "{} ({}) {}", now.format("%Y/%m/%d"), weekday, now.format("%H:%M:%S"))
    }
}

#[derive(Clone)]
struct Tee {
    file: Option<Arc<parking_lot::Mutex<File>>>,
}

struct TeeWriter {
    file: Option<Arc<parking_lot::Mutex<File>>>,
}

impl Write for TeeWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let _ = io::stdout().write_all(buf);
        if let Some(file) = &self.file {
            let _ = file.lock().write_all(buf);
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        let _ = io::stdout().flush();
        if let Some(file) = &self.file {
            let _ = file.lock().flush();
        }
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for Tee {
    type Writer = TeeWriter;

    fn make_writer(&'a self) -> Self::Writer {
        TeeWriter { file: self.file.clone() }
    }
}

/// 今回の起動で書き込むログファイル
pub struct LogFile {
    pub path: Option<PathBuf>,
}

fn open_log_file(folder: &Path) -> Option<(File, PathBuf)> {
    std::fs::create_dir_all(folder).ok()?;
    let date = Local::now().format("%Y-%m-%d").to_string();
    for n in 1..10000 {
        let path = folder.join(format!("{date}-{n}.log"));
        let gz = folder.join(format!("{date}-{n}.log.gz"));
        if path.exists() || gz.exists() {
            continue;
        }
        if let Ok(file) = OpenOptions::new().create_new(true).append(true).open(&path) {
            return Some((file, path));
        }
    }
    None
}

pub fn init() -> LogFile {
    let (file, path) = match open_log_file(Path::new("logs")) {
        Some((f, p)) => (Some(Arc::new(parking_lot::Mutex::new(f))), Some(p)),
        None => (None, None),
    };
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| {
        EnvFilter::new("info,serenity=warn,songbird=warn,tracing::span=warn,symphonia=warn,rustls=warn,hyper=warn,reqwest=warn,h2=warn")
    });
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_timer(JpTime)
        .with_target(false)
        .with_ansi(false)
        .with_writer(Tee { file })
        .init();
    LogFile { path }
}

/// `days` 日以上更新されていない `*.log` を gzip で圧縮する。展開して元の大きさと一致することを確認してから、元のファイルを消す。
pub fn compress_old_logs(folder: &Path, days: u64, current: Option<&Path>) {
    let days = days.max(1);
    let threshold = Duration::from_secs(days * 24 * 60 * 60);
    let entries = match std::fs::read_dir(folder) {
        Ok(e) => e,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("log") {
            continue;
        }
        if current.map(|c| c == path).unwrap_or(false) {
            continue;
        }
        let modified = match entry.metadata().and_then(|m| m.modified()) {
            Ok(m) => m,
            Err(_) => continue,
        };
        if SystemTime::now().duration_since(modified).unwrap_or_default() < threshold {
            continue;
        }
        let mut gz_name = path.as_os_str().to_owned();
        gz_name.push(".gz");
        let gz_path = PathBuf::from(gz_name);
        if gz_path.exists() {
            continue;
        }
        match compress_one(&path, &gz_path) {
            Ok(()) => tracing::info!("[LogCompress] 圧縮しました: {}", path.display()),
            Err(e) => {
                let _ = std::fs::remove_file(&gz_path);
                tracing::warn!("[LogCompress] 圧縮に失敗しました: {} ({e})", path.display());
            }
        }
    }
}

fn compress_one(path: &Path, gz_path: &Path) -> Result<()> {
    use flate2::read::GzDecoder;
    use flate2::write::GzEncoder;
    use flate2::Compression;

    let original_len = std::fs::metadata(path)?.len();
    {
        let mut input = File::open(path)?;
        let output = File::create(gz_path)?;
        let mut encoder = GzEncoder::new(output, Compression::default());
        io::copy(&mut input, &mut encoder)?;
        encoder.finish()?.sync_all()?;
    }
    // 展開して、元の大きさと一致することを確かめる
    let mut decoder = GzDecoder::new(File::open(gz_path)?);
    let mut total = 0u64;
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let n = decoder.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        total += n as u64;
    }
    if total != original_len {
        anyhow::bail!("展開した大きさが一致しません");
    }
    std::fs::remove_file(path)?;
    Ok(())
}
