//! 毎日、深夜 (既定は 4:00) に Bot のアップデートを確認して、新しいものがあれば更新して自動で再起動する。
//!
//! config.yml:
//! - `AutoUpdate.Enabled`: `false` で無効にする (既定は `true`)
//! - `AutoUpdate.Time`: 確認する時刻 `HH:mm` (既定は `04:00`)
//! - `AutoUpdate.Zone`: その時刻のタイムゾーン (既定は `Asia/Tokyo`)
//!
//! 状況は Bot オーナーの DM に送る (更新を始めたとき、失敗したとき、再起動して更新が完了したとき)。更新がなかったときは送らない。

use crate::app::App;
use crate::tools::{restarter as restart, updater};
use crate::utils::version::BUILD_NUMBER;
use chrono::{DateTime, NaiveTime, TimeZone};
use chrono_tz::Tz;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

const DEFAULT_TIME: &str = "04:00";
const DEFAULT_ZONE: &str = "Asia/Tokyo";
/// 再起動する前に data.yml に書いておき、再起動したあとに結果を知らせるためのキー
const PENDING_KEY: &str = "AutoUpdate.Pending";

static CHECKING: AtomicBool = AtomicBool::new(false);

/// 自動アップデートを始める。また、自動アップデートで再起動したあとなら、その結果を知らせる。
pub fn start(app: Arc<App>) {
    {
        let app = app.clone();
        tokio::spawn(async move { report_result(&app).await });
    }

    let config = &app.config;
    for (key, value) in [("AutoUpdate.Time", DEFAULT_TIME), ("AutoUpdate.Zone", DEFAULT_ZONE)] {
        if !config.contains(key) {
            config.set(key, value);
        }
    }
    if !config.contains("AutoUpdate.Enabled") {
        config.set("AutoUpdate.Enabled", true);
    }
    if !config.get_bool("AutoUpdate.Enabled", true) {
        return;
    }
    if updater::is_dev_build() {
        tracing::info!("[AutoUpdate] 開発者ビルドのため、自動アップデートは行いません。");
        return;
    }

    tokio::spawn(async move {
        loop {
            let next = next_run(&app);
            tracing::info!("[AutoUpdate] 次のアップデート確認: {}", next.format("%Y-%m-%d %H:%M %Z"));
            let wait = (next.with_timezone(&chrono::Utc) - chrono::Utc::now()).to_std().unwrap_or_default().max(Duration::from_secs(1));
            tokio::time::sleep(wait).await;
            // 更新して再起動したときは、ここには戻らない
            check(&app).await;
        }
    });
}

fn next_run(app: &App) -> DateTime<Tz> {
    let config = &app.config;
    let zone = config.get_string_or("AutoUpdate.Zone", DEFAULT_ZONE).parse::<Tz>().unwrap_or_else(|_| {
        tracing::warn!("[AutoUpdate] AutoUpdate.Zone が正しくないため、{DEFAULT_ZONE} を使います。");
        chrono_tz::Asia::Tokyo
    });
    let time = NaiveTime::parse_from_str(&config.get_string_or("AutoUpdate.Time", DEFAULT_TIME), "%H:%M").unwrap_or_else(|_| {
        tracing::warn!("[AutoUpdate] AutoUpdate.Time が正しくないため、{DEFAULT_TIME} を使います。");
        NaiveTime::from_hms_opt(4, 0, 0).unwrap()
    });
    let now = chrono::Utc::now().with_timezone(&zone);
    let today = now.date_naive();
    (0..3)
        .filter_map(|days| zone.from_local_datetime(&(today + chrono::Days::new(days)).and_time(time)).earliest())
        .find(|candidate| *candidate > now)
        .unwrap_or_else(|| now + chrono::Duration::days(1))
}

/// 最新のバージョンを確認して、新しいものがあれば更新して再起動する。(毎日の自動アップデートと、コンソールの `/update` から)
/// すでに確認している最中なら、何もしない。
pub async fn check(app: &Arc<App>) {
    if CHECKING.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
        tracing::info!("[AutoUpdate] すでにアップデートを確認しています。");
        return;
    }
    do_check(app).await;
    CHECKING.store(false, Ordering::SeqCst);
}

async fn do_check(app: &Arc<App>) {
    let release = match updater::latest_release(&app.http_client).await {
        Ok(release) => release,
        Err(e) => return fail(app, format!("アップデートの確認に失敗しました。({e})")).await,
    };
    match updater::compare(&release.number) {
        updater::Status::Same => return tracing::info!("[AutoUpdate] 最新のバージョン ({}) を使用しています。", release.number),
        updater::Status::Older => {
            return tracing::info!("[AutoUpdate] 最新のリリース ({}) が使用中のバージョン ({BUILD_NUMBER}) より古いため、更新しません。", release.number)
        }
        updater::Status::Newer => {}
    }
    if !release.has_asset() {
        return fail(app, format!("最新のリリース ({}) に {} が添付されていません。", release.number, updater::asset_name())).await;
    }

    tracing::info!("[AutoUpdate] アップデートを確認しました。{BUILD_NUMBER} -> {}", release.number);
    // 再起動できないと、手動で再起動するまで古いまま動き続けるので、置き換えるのは再起動できるときだけにする
    if restart::start_script(&app.config).is_none() {
        let message = format!("新しいバージョン ({}) がありますが、起動スクリプトがないため自動では更新しません。!update で更新して、手動で再起動してください。\n{}", release.number, release.url);
        return fail(app, message).await;
    }
    let pending = match updater::install(&app.http_client, &release).await {
        Ok(pending) => pending,
        Err(e) => return fail(app, format!("新しいバージョン ({}) の更新に失敗しました。({e})", release.number)).await,
    };
    tracing::info!("[AutoUpdate] {} を更新しました。", pending.map(|p| p.display().to_string()).unwrap_or_else(|| "実行ファイル".to_string()));

    if !restart::schedule_restart(&app.config) {
        return fail(app, format!("新しいバージョン ({}) に更新しましたが、再起動を用意できませんでした。手動で再起動してください。", release.number)).await;
    }
    // 再起動したあとに、更新が終わったことを知らせるための記録。終了するときに、data.yml に保存される
    app.data.set(&format!("{PENDING_KEY}.From"), BUILD_NUMBER);
    app.data.set(&format!("{PENDING_KEY}.To"), release.number.as_str());

    tracing::info!("[AutoUpdate] 再起動します。");
    app.notify_bot_owners(&format!("🔄 **自動アップデート**\n新しいバージョンをインストールしました。再起動します。\n現在: **{BUILD_NUMBER}** → 最新: **{}**\n{}", release.number, release.url)).await;
    app.exit(0);
}

/// 自動アップデートのあとの起動なら、更新できたかどうかを Bot オーナーに知らせる。
async fn report_result(app: &Arc<App>) {
    if !app.data.contains(PENDING_KEY) {
        return;
    }
    let from = app.data.get_string_or(&format!("{PENDING_KEY}.From"), "");
    let to = app.data.get_string_or(&format!("{PENDING_KEY}.To"), "");
    app.data.remove(PENDING_KEY);
    app.data.save_if_dirty();

    if BUILD_NUMBER.eq_ignore_ascii_case(&to) {
        tracing::info!("[AutoUpdate] {from} -> {to} の更新が完了しました。");
        app.notify_bot_owners(&format!("✅ **自動アップデート**\n更新が完了しました。バージョン **{from}** → **{to}** で起動しました。")).await;
    } else {
        let now = if BUILD_NUMBER.is_empty() { "開発者ビルド" } else { BUILD_NUMBER };
        tracing::warn!("[AutoUpdate] {from} -> {to} に更新するはずでしたが、{now} で起動しています。");
        app.notify_bot_owners(&format!("⚠️ **自動アップデート**\n**{to}** に更新するはずでしたが、**{now}** で起動しています。実行ファイルの置き換えか、起動スクリプトを確認してください。")).await;
    }
}

/// 失敗をログに出して、Bot オーナーにも知らせる。
async fn fail(app: &Arc<App>, message: String) {
    tracing::warn!("[AutoUpdate] {message}");
    app.notify_bot_owners(&format!("⚠️ **自動アップデート**\n{message}")).await;
}

/// コンソールの `/update` (`check_only` なら `/update check`)
pub async fn console(app: &Arc<App>, check_only: bool) {
    if updater::is_dev_build() {
        return tracing::info!("[Console] 開発者ビルドを使用しているため、アップデートを確認できません。({})", updater::RELEASES_URL);
    }
    if !check_only {
        return check(app).await;
    }
    match updater::latest_release(&app.http_client).await {
        Err(e) => tracing::warn!("[Console] アップデートの確認に失敗しました。({e})"),
        Ok(release) => match updater::compare(&release.number) {
            updater::Status::Same => tracing::info!("[Console] 最新のバージョン ({BUILD_NUMBER}) を使用しています。"),
            updater::Status::Older => tracing::info!("[Console] 最新のリリース ({}) は、使用中のバージョン ({BUILD_NUMBER}) より古いです。", release.number),
            updater::Status::Newer => tracing::info!("[Console] 新しいバージョンがあります。{BUILD_NUMBER} -> {} (/update で更新します)\n{}", release.number, release.url),
        },
    }
}
