use crate::classes::base_command::Command;
use crate::classes::panda_message_event::Ctx;
use crate::utils::util::{self};
use async_trait::async_trait;
use super::*;

pub struct Version;

#[async_trait]
impl Command for Version {
    fn command(&self) -> &'static str {
        "!version"
    }
    fn aliases(&self) -> &'static [&'static str] {
        &["!stats"]
    }
    fn description(&self) -> Option<&'static str> {
        Some("Bot の詳細情報を表示")
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("version").description("Bot の詳細情報を表示"))
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        use crate::utils::version::*;
        let app = &ctx.app;
        let (total, available, process) = tokio::task::spawn_blocking(|| {
            let mut system = sysinfo::System::new();
            system.refresh_memory();
            let pid = sysinfo::get_current_pid().ok();
            let process = pid.and_then(|pid| {
                system.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[pid]), true);
                system.process(pid).map(|p| p.memory())
            });
            (system.total_memory(), system.available_memory(), process.unwrap_or(0))
        })
        .await
        .unwrap_or((0, 0, 0));
        let (guilds, text_channels, voice_channels, users) = {
            let cache = &ctx.sctx.cache;
            let mut text = 0;
            let mut voice = 0;
            for id in cache.guilds() {
                if let Some(g) = cache.guild(id) {
                    text += g.channels.values().filter(|c| c.kind == ChannelType::Text).count();
                    voice += g.channels.values().filter(|c| c.kind == ChannelType::Voice).count();
                }
            }
            (cache.guilds().len(), text, voice, cache.user_count())
        };
        let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
        let mut message = String::from("```");
        message += &format!("PandaEntus 起動日: {}\n", app.startup.format("%Y/%m/%d %H:%M:%S"));
        message += &format!("PandaEntus 稼働日: {}\n\n", util::uptime_text(app.startup));
        message += &format!("サーバー起動日: {}\n", system_uptime_text());
        message += &format!("利用可能コア数: {cores}\n\n");
        message += "メモリ空き状態:\n";
        message += &format!("  空き状態: {}\n", util::format_size(available as f64));
        message += &format!("  使用容量: {}\n", util::format_size(process as f64));
        message += &format!("  最大容量: {}\n\n", util::format_size(total as f64));
        message += "サーバー情報:\n";
        message += &format!("  サーバー数: {guilds}\n");
        message += &format!("  テキストチャンネル数: {text_channels}\n");
        message += &format!("  ボイスチャンネル数: {voice_channels}\n");
        message += &format!("  ユーザー数: {users}\n\n");
        message += "バージョン情報:\n";
        message += &format!("  Rust: {}\n", RUSTC_VERSION.trim_start_matches("rustc "));
        let build = if BUILD_NUMBER.is_empty() { String::new() } else { format!(" (v{BUILD_NUMBER})") };
        message += &format!("  PandaEntus: {VERSION}{build}, Build Time: {BUILD_TIME}, Git: {}\n", if GIT_SHA.is_empty() { "unknown" } else { GIT_SHA });
        message += &format!("  serenity: {SERENITY_VERSION}\n");
        message += &format!("  songbird: {SONGBIRD_VERSION}");
        message += "```";
        ctx.say(message).await;
    }
}
