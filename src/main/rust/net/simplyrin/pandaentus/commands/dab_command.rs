use crate::classes::base_command::Command;
use crate::classes::panda_message_event::Ctx;
use async_trait::async_trait;
use serenity::all::*;

pub struct Dab;

#[async_trait]
impl Command for Dab {
    fn command(&self) -> &'static str {
        "!dab"
    }
    fn description(&self) -> Option<&'static str> {
        Some("<o/ ｲｲﾈ!")
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("dab").description("<o/ ｲｲﾈ!"))
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        let asi = "\n   |\n  /\\";
        let frames = ["\\o>", "<o/"];
        let mut message: Option<Message> = None;
        for i in 0..=5usize {
            match &mut message {
                None => message = ctx.say(format!("<o/{asi}")).await,
                Some(m) => {
                    let _ = m.edit(ctx.http(), EditMessage::new().content(format!("{}{asi}", frames[(i - 1) % frames.len()]))).await;
                }
            }
            tokio::time::sleep(std::time::Duration::from_millis(400)).await;
        }
        tokio::time::sleep(std::time::Duration::from_millis(2500)).await;
        if let Some(m) = &ctx.message {
            let _ = m.delete(ctx.http()).await;
        }
        if let Some(m) = &message {
            let _ = m.delete(ctx.http()).await;
        }
    }
}
