//! コンソール (標準入力) から `/restart` `/stop` などを実行できるようにする。

use crate::app::App;
use crate::utils::util::STOP_EXIT_CODE;
use std::io::BufRead;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// 1 秒間に読み込める行数の上限。これを超えるのは、人が打ったのではなく、
/// Bot 自身の出力が標準入力に戻ってきている (systemd で StandardOutput が入力と同じになっているなど) ので、止める
const MAX_LINES_PER_SECOND: usize = 50;

/// 標準入力を読み込んで、コマンドを実行する。別のスレッドで動くので、すぐに戻る。
pub fn start(app: Arc<App>) {
    let runtime = tokio::runtime::Handle::current();
    let _ = std::thread::Builder::new().name("console".into()).spawn(move || read(app, runtime));
}

fn read(app: Arc<App>, runtime: tokio::runtime::Handle) {
    let stdin = std::io::stdin();
    let mut window_start = Instant::now();
    let mut count = 0usize;
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if window_start.elapsed() >= Duration::from_secs(1) {
            window_start = Instant::now();
            count = 0;
        }
        count += 1;
        if count > MAX_LINES_PER_SECOND {
            tracing::warn!("[Console] 入力が多すぎるため、コンソールコマンドを止めます。標準出力が標準入力につながっていないか確認してください。(systemd では StandardOutput=journal を指定します)");
            return;
        }
        execute(&app, &runtime, &line);
    }
    tracing::info!("[Console] 標準入力が使えないため、コンソールコマンドは使えません。");
}

/// 1 行分のコマンドを実行する。
fn execute(app: &Arc<App>, runtime: &tokio::runtime::Handle, line: &str) {
    let trimmed = line.trim().trim_start_matches('/').trim();
    let mut parts = trimmed.split_whitespace();
    let name = parts.next().unwrap_or("").to_lowercase();
    match name.as_str() {
        "" => {}
        "help" | "?" => help(),
        "update" => match parts.next() {
            None => {
                let app = app.clone();
                runtime.spawn(async move { crate::tools::auto_updater::console(&app, false).await });
            }
            Some(arg) if arg.eq_ignore_ascii_case("check") => {
                let app = app.clone();
                runtime.spawn(async move { crate::tools::auto_updater::console(&app, true).await });
            }
            Some(_) => tracing::info!("[Console] 使用方法: /update [check]"),
        },
        "restart" => {
            if !crate::tools::restarter::schedule_restart(&app.config) {
                tracing::warn!("[Console] 再起動用のスクリプトが見つかりません。config.yml の Bot.Restart-Script を確認してください。");
                return;
            }
            tracing::info!("[Console] 再起動します。");
            app.exit(0);
        }
        "stop" => {
            tracing::info!("[Console] 停止します。");
            app.exit(STOP_EXIT_CODE);
        }
        _ => tracing::info!("[Console] 不明なコマンドです: /{name} (/help で使えるコマンドを表示します)"),
    }
}

fn help() {
    tracing::info!(
        "[Console] 使えるコマンド:\n/help            このメッセージを表示します。\n/restart         Bot を再起動します。\n/update          最新のバージョンを確認して、新しいものがあれば更新して再起動します。\n/update check    最新のバージョンを確認するだけで、更新はしません。\n/stop            Bot を停止します。(終了コード {STOP_EXIT_CODE})"
    );
}
