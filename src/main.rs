//! PandaEntus: 身内鯖の Discord Bot

mod activity;
mod app;
mod command;
mod config;
mod ctx;
mod fun;
mod games;
mod guildx;
mod handler;
mod info;
mod media;
mod music;
mod owner;
mod poll;
mod system;
mod tts;
mod util;
mod version;
mod voice;

use app::{App, Discord};
use config::Config;
use serenity::all::GatewayIntents;
use serenity::Client;
use songbird::SerenityInit;
use std::path::Path;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

/// 無ければ作って、読み込む
fn load_config(path: &str, defaults: impl FnOnce(&Config)) -> anyhow::Result<Arc<Config>> {
    let existed = Path::new(path).exists();
    let config = Config::load(path)?;
    if !existed {
        defaults(&config);
        config.save()?;
    }
    Ok(Arc::new(config))
}

#[tokio::main]
async fn main() {
    let log = system::logging::init();
    // パニックもログに残す
    std::panic::set_hook(Box::new(|info| tracing::error!("パニック: {info}")));

    if let Err(e) = run(log).await {
        tracing::error!("{e:#}");
        std::process::exit(1);
    }
}

async fn run(log: rinstream::Logger) -> anyhow::Result<()> {
    if version::GIT_SHA.is_empty() {
        tracing::info!("あなたは現在開発者ビルドを使用しています。");
    }
    tracing::info!("Loading files...");
    tracing::info!("Build-Version: {}{}", version::BUILD_TIME, if version::BUILD_NUMBER.is_empty() { String::new() } else { format!(" (v{})", version::BUILD_NUMBER) });

    let config = load_config("config.yml", |c| {
        c.set("Token", "BOT_TOKEN_HERE");
        c.set("Admin-ID", "YOUR_ACCOUNT_ID_HERE");
        c.set("BotOwnerList", vec!["YOUR_ACCOUNT_ID_HERE".to_string()]);
        c.set("VoiceTextApiKey", "VOICETEXT_API_KEY_HERE");
        c.set("Message-Type.Enable-Simple-Mode", false);
    })?;
    let data = load_config("data.yml", |d| d.set("OutenMaster", 3))?;

    // config.yml に混在していた Bot のデータ (Guild, YouTube の動画情報など) を data.yml へ移す
    let moved = config::migration::migrate(&config, &data);
    if moved > 0 {
        // 念のため、移行前の config.yml を一度だけ退避しておく (移行はメモリ上だけなので、ファイルはまだ元のまま)
        let backup = Path::new("config.yml.before-data-migration");
        if !backup.exists() && Path::new("config.yml").exists() {
            std::fs::copy("config.yml", backup)?;
        }
        // data.yml を先に保存する。途中で止まっても、次回起動時に重複分は data.yml 側が優先されて再度移行される
        data.save()?;
        config.save()?;
        tracing::info!("config.yml から data.yml へ {moved} 件のデータを移行しました。(退避: config.yml.before-data-migration)");
    }
    let activity = load_config("activity.yml", |_| {})?;
    let pool = load_config("pool.yml", |_| {})?;

    if config.get_nonempty("Bot.Restart-Script").is_none() {
        config.set("Bot.Restart-Script", system::restart::default_script());
    }
    // 古いログ (logs フォルダの *.log) を gzip で圧縮する。起動を遅らせないように、別のスレッドで行う
    if !config.contains("LogCompress.Enabled") {
        config.set("LogCompress.Enabled", true);
    }
    if !config.contains("LogCompress.Days") {
        config.set("LogCompress.Days", 1);
    }
    if config.get_bool("LogCompress.Enabled", true) {
        let days = config.get_i64("LogCompress.Days", 1).max(1) as u64;
        log.compress_old_logs(days);
    }
    if !config.contains("Console.Enabled") {
        config.set("Console.Enabled", true);
    }

    let token = config.get_string_or("Token", "");
    if token == "BOT_TOKEN_HERE" || token.trim().is_empty() {
        tracing::error!("Discord Bot Token を config.yml に入力してください！");
        std::process::exit(0);
    }

    let tools = Arc::new(system::tools::Tools::new(config.clone(), data.clone()));
    let http_client = reqwest::Client::builder().user_agent(util::BOT_USER_AGENT).connect_timeout(Duration::from_secs(15)).build()?;
    // YouTube へのアクセスだけを別の IP (WireGuard 等) 経由にする
    let proxy_client = match tools.proxy_url() {
        Some(url) => {
            tracing::info!("YouTube へのアクセスをプロキシ経由に設定しました。");
            reqwest::Client::builder().user_agent(util::BOT_USER_AGENT).connect_timeout(Duration::from_secs(15)).proxy(reqwest::Proxy::all(url)?).build()?
        }
        None => http_client.clone(),
    };
    let songbird = songbird::Songbird::serenity();

    let app = Arc::new(App {
        token: token.clone(),
        config: config.clone(),
        data: data.clone(),
        activity,
        pool,
        startup: chrono::Local::now(),
        http_client,
        proxy_client: proxy_client.clone(),
        songbird: songbird.clone(),
        discord: OnceLock::new(),
        tools: tools.clone(),
        music: Default::default(),
        time_manager: Default::default(),
        call_times: Default::default(),
        reaction_messages: Default::default(),
        commands: OnceLock::new(),
        game: games::Games::new(),
        vc_names: Default::default(),
        tts: tts::TtsManager::new(&config),
        coefont: tts::coefont::CoeFont::new(proxy_client, data.clone()),
        activity_games: Default::default(),
    });
    let _ = app.commands.set(command::all());
    for command in app.commands.get().into_iter().flatten() {
        tracing::info!("[Command:Register] {}", command.command());
    }

    let intents = GatewayIntents::all();
    let mut client = Client::builder(&token, intents).event_handler(handler::Handler::new(app.clone())).register_songbird_with(songbird).await?;
    let _ = app.discord.set(Discord { http: client.http.clone(), cache: client.cache.clone() });

    // yt-dlp と ffmpeg の用意と、定期的な更新
    tools.start();
    // 毎日、アップデートを確認する
    system::auto_update::start(app.clone());
    app.tts.start_worker(app.clone());
    // コンソール (標準入力) から /restart /stop などを実行できるようにする
    if config.get_bool("Console.Enabled", true) {
        system::console::start(app.clone());
    }
    // 定期的な保存
    {
        let app = app.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(60)).await;
                app.save_all();
            }
        });
    }
    // 終了のシグナルを受けたら、設定を保存してから終了する
    {
        let app = app.clone();
        tokio::spawn(async move {
            wait_for_shutdown_signal().await;
            tracing::info!("終了します。");
            app.exit(0);
        });
    }

    client.start_autosharded().await?;
    Ok(())
}

async fn wait_for_shutdown_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        let mut term = signal(SignalKind::terminate()).expect("SIGTERM");
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = term.recv() => {}
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}
