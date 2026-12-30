use crate::classes::base_command::{Command, Group};
use crate::classes::panda_message_event::Ctx;
use crate::utils::util::colors;
use async_trait::async_trait;
use super::*;

pub struct ForceLoop;

#[async_trait]
impl Command for ForceLoop {
    fn command(&self) -> &'static str {
        "!forceloop"
    }
    fn description(&self) -> Option<&'static str> {
        Some("通話に Bot しか参加していない状態でもループ再生を続けます。")
    }
    fn group(&self) -> Group {
        Group::Youtube
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("forceloop").description("通話に Bot しか参加していない状態でもループ再生を続けます。"))
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        let state = ctx.app.music.state(ctx.guild_id);
        let embed = {
            let mut st = state.lock().await;
            if st.force_loop.is_some() {
                st.force_loop = None;
                st.previous = None;
                CreateEmbed::new().colour(color(colors::RED)).description("🔁 強制ループ再生を無効にしました。")
            } else if let Some(previous) = st.previous.clone() {
                st.force_loop = Some(previous);
                CreateEmbed::new().colour(color(colors::GREEN)).description("🔁 強制ループ再生を有効にしました。")
            } else {
                CreateEmbed::new().colour(color(colors::RED)).description("ループ再生できる曲がありません。")
            }
        };
        ctx.say_embed(embed).await;
        // 無効にしたときに通話に誰もいなければ、退出する
        ctx.app.leave_if_alone(ctx.guild_id).await;
    }
}
