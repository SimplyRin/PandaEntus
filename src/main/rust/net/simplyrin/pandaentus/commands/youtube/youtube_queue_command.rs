use crate::classes::base_command::{Command, Group};
use crate::classes::panda_message_event::Ctx;
use crate::utils::util::colors;
use async_trait::async_trait;
use super::*;

pub struct Queue;

#[async_trait]
impl Command for Queue {
    fn command(&self) -> &'static str {
        "!queue"
    }
    fn aliases(&self) -> &'static [&'static str] {
        &["!playlist"]
    }
    fn description(&self) -> Option<&'static str> {
        Some("次に再生される曲を確認")
    }
    fn group(&self) -> Group {
        Group::Youtube
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("queue").description("次に再生される曲を確認"))
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        let state = ctx.app.music.state(ctx.guild_id);
        let (queue, loop_track) = {
            let st = state.lock().await;
            (st.queue.iter().map(|t| t.title.clone()).collect::<Vec<_>>(), st.loop_track.clone())
        };
        if let Some(at) = loop_track {
            let embed = CreateEmbed::new()
                .colour(color(colors::CYAN))
                .author(CreateEmbedAuthor::new("🔁 ループ再生が有効になっています。"))
                .description(format!("🎵 再生中の音楽: {}", at.title))
                .footer(CreateEmbedFooter::new("詳細: !nowplaying, ループ無効: !loop"));
            ctx.say_embed(embed).await;
            return;
        }
        if queue.is_empty() {
            ctx.say("次に再生が予定されている曲はありません。\n!play を使用することで、プレイリストに追加することができます。").await;
            return;
        }
        let mut embed = CreateEmbed::new();
        if let Some(np) = ctx.app.music.now_playing(ctx.guild_id).await {
            embed = embed.author(CreateEmbedAuthor::new(format!("🎵 再生中の音楽: {}", np.meta.title)));
        }
        let mut message = String::new();
        for (i, title) in queue.iter().enumerate() {
            message += &format!("**{}:** __{title}__\n", i + 1);
        }
        if message.chars().count() >= 1800 {
            message = message.chars().take(1800).collect();
        }
        embed = embed.description(message).colour(color(colors::CYAN)).footer(CreateEmbedFooter::new("追加: !play, スキップ: !skip, シャッフル: !shuffle"));
        ctx.say_embed(embed).await;
    }
}
