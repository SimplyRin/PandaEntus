use crate::classes::base_command::{Command, Group};
use crate::classes::panda_message_event::Ctx;
use crate::utils::util::colors;
use async_trait::async_trait;
use super::*;

pub struct Loop;

#[async_trait]
impl Command for Loop {
    fn command(&self) -> &'static str {
        "!loop"
    }
    fn description(&self) -> Option<&'static str> {
        Some("再生中の曲をループ")
    }
    fn group(&self) -> Group {
        Group::Youtube
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("loop").description("再生中の曲をループ"))
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        let state = ctx.app.music.state(ctx.guild_id);
        let embed = {
            let mut st = state.lock().await;
            if st.loop_track.is_some() {
                st.loop_track = None;
                st.previous = None;
                CreateEmbed::new().colour(color(colors::RED)).description("🔁 ループ再生を無効にしました。")
            } else if let Some(previous) = st.previous.clone() {
                st.loop_track = Some(previous);
                CreateEmbed::new().colour(color(colors::GREEN)).description("🔁 ループ再生を有効にしました。")
            } else {
                CreateEmbed::new().colour(color(colors::RED)).description("ループ再生できる曲がありません。")
            }
        };
        ctx.say_embed(embed).await;
    }
}
