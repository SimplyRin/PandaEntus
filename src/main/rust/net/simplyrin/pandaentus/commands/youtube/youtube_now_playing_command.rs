use crate::classes::base_command::{Command, Group};
use crate::classes::panda_message_event::Ctx;
use crate::utils::util::colors;
use async_trait::async_trait;
use super::*;

pub struct NowPlaying;

#[async_trait]
impl Command for NowPlaying {
    fn command(&self) -> &'static str {
        "!nowplaying"
    }
    fn aliases(&self) -> &'static [&'static str] {
        &["!np"]
    }
    fn description(&self) -> Option<&'static str> {
        Some("現在再生中の曲を確認")
    }
    fn group(&self) -> Group {
        Group::Youtube
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("nowplaying").description("現在再生中の曲を確認"))
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        let Some(np) = ctx.app.music.now_playing(ctx.guild_id).await else {
            ctx.say(NOT_PLAYING).await;
            return;
        };
        let position = np.position.as_secs_f64();
        let duration = np.meta.duration.map(|d| d.as_secs_f64()).unwrap_or(0.0);
        // 長さが不明なトラック (ライブ配信など) は 0% として扱う
        let progress = if duration > 0.0 { ((position / duration) * 100.0 * 100.0).floor() / 100.0 } else { 0.0 };
        let bar_length = 20usize;
        let bar_pos = ((progress / 5.0) as usize).min(bar_length - 1);
        let bar: String = (0..bar_length).map(|i| if i == bar_pos { '●' } else { '　' }).collect();
        let looping = ctx.app.music.state(ctx.guild_id).lock().await.loop_track.is_some();
        let prefix = if np.paused {
            "⏸"
        } else if looping {
            "🔁"
        } else {
            "▶"
        };
        let embed = CreateEmbed::new()
            .colour(color(colors::GREEN))
            .description(format!("{prefix} {} / {}: ~~{bar}~~", crate::utils::util::format_millis(np.position.as_millis() as u64), crate::utils::util::format_millis(np.meta.duration.map(|d| d.as_millis() as u64).unwrap_or(0))))
            .field("🎵 再生中の音楽", &np.meta.title, false)
            .field("💿 アーティスト/チャンネル", &np.meta.author, false)
            .field("🔗 リンク", np.meta.link(), false);
        ctx.say_embed(embed).await;
    }
}
