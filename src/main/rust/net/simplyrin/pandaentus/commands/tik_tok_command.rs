use crate::classes::base_command::{Command, MatchType};
use crate::classes::panda_message_event::Ctx;
use crate::utils::util::{self};
use async_trait::async_trait;
use serenity::all::*;
use std::path::PathBuf;
use std::time::Duration;

/// Discord に添付できるファイルの大きさの上限 (ブーストレベルによる)
fn max_file_size(ctx: &Ctx) -> u64 {
    const MB: u64 = 1024 * 1024;
    match ctx.sctx.cache.guild(ctx.guild_id).map(|g| g.premium_tier) {
        Some(PremiumTier::Tier2) => 50 * MB,
        Some(PremiumTier::Tier3) => 100 * MB,
        _ => 10 * MB,
    }
}

pub struct TikTok;

#[async_trait]
impl Command for TikTok {
    fn command(&self) -> &'static str {
        "https://vt.tiktok.com/"
    }
    fn match_type(&self) -> MatchType {
        MatchType::StartsWith
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        let Some(url) = args.first().and_then(|a| util::safe_url(a, "tiktok.com")) else { return };
        let id = util::short_id();
        let folder = PathBuf::from("tiktok");
        let _ = std::fs::create_dir_all(&folder);
        tracing::info!("[TikTok] [{id}] Downloading: {url}");
        let output = folder.join(format!("{id}.%(ext)s"));
        // Discord でそのまま再生できるように、H.264 の動画を優先する
        let result = ctx.app.tools.run_yt_dlp(&["-S".into(), "vcodec:h264".into(), "--output".into(), std::path::absolute(&output).unwrap_or(output).to_string_lossy().into_owned(), "--".into(), url], Duration::from_secs(300)).await;
        let downloaded = find_downloaded(&folder, &id);
        let outcome = self.send(ctx, &id, result.as_ref().map(|r| r.success()).unwrap_or(false), downloaded.as_ref(), result.as_ref().map(|r| r.describe_failure())).await;
        let _ = outcome;
        // 途中で止まったときの .part なども含めて片付ける
        if let Ok(entries) = std::fs::read_dir(&folder) {
            for e in entries.flatten() {
                if e.file_name().to_string_lossy().starts_with(&format!("{id}.")) {
                    let _ = std::fs::remove_file(e.path());
                }
            }
        }
    }
}

impl TikTok {
    async fn send(&self, ctx: &Ctx, id: &str, success: bool, downloaded: Option<&PathBuf>, failure: Option<String>) {
        let Some(downloaded) = downloaded.filter(|_| success) else {
            tracing::warn!("[TikTok] [{id}] ダウンロードに失敗しました: {}", failure.unwrap_or_else(|| "yt-dlp を使用できません".into()));
            ctx.say("TikTok の動画を取得できませんでした。").await;
            return;
        };
        let size = std::fs::metadata(downloaded).map(|m| m.len()).unwrap_or(0);
        if size > max_file_size(ctx) {
            ctx.say(format!("動画が大きすぎるため、送信できませんでした。({})", util::format_size(size as f64))).await;
            return;
        }
        // tiktok チャンネルがあればそちらへ、なければ実行したチャンネルへ送信する
        let tiktok = ctx.sctx.cache.guild(ctx.guild_id).and_then(|g| crate::utils::guildx::text_channels_by_name(&g, "tiktok").first().copied());
        let channel = tiktok.unwrap_or(ctx.channel_id);
        tracing::info!("[TikTok] [{id}] Sending to {}", channel.get());
        let extension = downloaded.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
        let attachment = match CreateAttachment::path(downloaded).await {
            Ok(mut a) => {
                a.filename = format!("tiktok-{id}.{extension}");
                a
            }
            Err(e) => {
                tracing::warn!("[TikTok] [{id}] {e}");
                return;
            }
        };
        let mut message = CreateMessage::new().add_file(attachment);
        if tiktok.is_some() {
            message = message.content(format!("<@{}>", ctx.user.id.get()));
        }
        if let Err(e) = channel.send_message(ctx.http(), message).await {
            tracing::warn!("[TikTok] [{id}] 送信できませんでした: {e}");
        }
    }
}

fn find_downloaded(folder: &PathBuf, id: &str) -> Option<PathBuf> {
    std::fs::read_dir(folder).ok()?.flatten().map(|e| e.path()).find(|p| p.is_file() && p.file_name().map(|n| n.to_string_lossy().starts_with(&format!("{id}.")) && !n.to_string_lossy().ends_with(".part")).unwrap_or(false))
}
