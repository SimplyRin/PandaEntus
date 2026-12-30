use crate::app::ReactionMessage;
use crate::classes::base_command::{Command, MatchType};
use crate::classes::panda_message_event::Ctx;
use async_trait::async_trait;
use super::*;

pub struct Download;

#[async_trait]
impl Command for Download {
    fn command(&self) -> &'static str {
        "https://www.youtube.com/watch?v="
    }
    fn aliases(&self) -> &'static [&'static str] {
        &["https://youtu.be/", "https://soundcloud.com/"]
    }
    fn match_type(&self) -> MatchType {
        MatchType::StartsWith
    }
    fn send_typing(&self) -> bool {
        false
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        let Some(message) = &ctx.message else { return };
        let url = args.first().cloned().unwrap_or_default();
        // SoundCloud のユーザーページ (曲ではないもの) には反応しない
        if url.starts_with("https://soundcloud.com/") && !url.contains('-') && url.split('/').count() <= 4 {
            return;
        }
        // "download" という名前の絵文字があればそれを、なければサーバーの最初の絵文字を使う
        let emoji = ctx.sctx.cache.guild(ctx.guild_id).and_then(|g| {
            let mut emojis: Vec<&Emoji> = g.emojis.values().collect();
            emojis.sort_by_key(|e| e.id);
            emojis.iter().rev().find(|e| e.name == "download").or_else(|| emojis.first()).map(|e| (e.id, e.name.clone(), e.animated))
        });
        let Some((id, name, animated)) = emoji else { return };
        if message.react(ctx.http(), ReactionType::Custom { animated, id, name: Some(name.clone()) }).await.is_err() {
            return;
        }
        ctx.app.reaction_messages.lock().push(ReactionMessage { message_id: message.id, channel_id: message.channel_id, content: message.content.clone(), emoji_name: name });
    }
}
