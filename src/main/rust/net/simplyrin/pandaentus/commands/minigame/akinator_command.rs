use crate::classes::base_command::Command;
use crate::classes::panda_message_event::Ctx;
use async_trait::async_trait;
use serenity::all::*;

pub struct Akinator;

#[async_trait]
impl Command for Akinator {
    fn command(&self) -> &'static str {
        "!akinator"
    }
    fn description(&self) -> Option<&'static str> {
        Some("アキネーターに接続")
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("akinator").description("アキネーターに接続"))
    }
    // /akinator では開始ユーザーだけに見える返信をするため、チャンネルに入力中表示を出さない
    fn send_typing(&self) -> bool {
        false
    }
    // 開始ユーザーだけに見える返信にするので、「考え中」で受け付けず、直接応答する
    fn defer_slash(&self) -> bool {
        false
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        if let Some(slash) = &ctx.slash {
            // 開始ユーザーだけに見えるメッセージで、全体プレイにするか自分だけで遊ぶかを聞く
            ctx.app.game.akinator.prompt_mode(&ctx.app, slash).await;
            return;
        }
        // !akinator はチャンネル全体でプレイする
        ctx.app.game.akinator.start_public(&ctx.app, ctx.channel_id, &ctx.user, ctx.member_name.clone()).await;
    }
}
