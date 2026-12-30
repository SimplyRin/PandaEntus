use crate::classes::base_command::{Command, MatchType};
use crate::classes::panda_message_event::Ctx;
use crate::utils::util::{self};
use async_trait::async_trait;
use std::time::Duration;

pub struct InstaReel;

#[async_trait]
impl Command for InstaReel {
    fn command(&self) -> &'static str {
        "https://www.instagram.com/reel/"
    }
    fn match_type(&self) -> MatchType {
        MatchType::StartsWith
    }
    fn send_typing(&self) -> bool {
        false
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        let Some(first) = args.first() else { return };
        let Some(url) = util::safe_url(first.split('?').next().unwrap_or(""), "instagram.com") else { return };
        let id = util::short_id();
        tracing::info!("[InstaReel] [{id}] Checking: {url}");
        let result = ctx.app.tools.run_yt_dlp(&["--get-url".into(), "--".into(), url], Duration::from_secs(120)).await;
        let Some(result) = result.filter(|r| r.success()) else {
            tracing::warn!("[InstaReel] [{id}] 取得に失敗しました");
            return;
        };
        for line in result.stdout {
            tracing::info!("[InstaReel] [{id}] {line}");
            if line.to_lowercase().starts_with("https://") {
                ctx.say(line.trim().to_string()).await;
            }
        }
    }
}
