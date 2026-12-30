use crate::classes::base_command::{Command, Group};
use crate::classes::panda_message_event::Ctx;
use async_trait::async_trait;
use super::*;

pub struct Volume;

#[async_trait]
impl Command for Volume {
    fn command(&self) -> &'static str {
        "!volume"
    }
    fn description(&self) -> Option<&'static str> {
        Some("ボリュームを調節")
    }
    fn group(&self) -> Group {
        Group::Youtube
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("volume").description("ボリュームを調節").add_option(CreateCommandOption::new(CommandOptionType::Integer, "音量", "1-100 で音量を調節").required(true).min_int_value(1).max_int_value(100)))
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        let arguments: Vec<String> = if ctx.is_slash() { vec!["!volume".into(), ctx.slash_option("音量").unwrap_or_default()] } else { args.to_vec() };
        if arguments.len() > 1 {
            if let Ok(volume) = arguments[1].parse::<i64>() {
                if (1..=100).contains(&volume) {
                    ctx.app.data.set(&format!("Guild.{}.Voice-Volume", ctx.guild_id.get()), volume);
                    ctx.app.data.save_if_dirty();
                    ctx.app.music.set_volume(&ctx.app, ctx.guild_id).await;
                    ctx.say(format!("ボリュームを {volume} に変更しました。")).await;
                    return;
                }
            }
        }
        ctx.say("使用方法: !volume <1-100>").await;
    }
}
