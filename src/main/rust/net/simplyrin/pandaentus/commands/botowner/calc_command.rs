
use crate::classes::base_command::{Command, MatchType, Permission};
use crate::classes::panda_message_event::Ctx;
use crate::utils::util::colors;
use async_trait::async_trait;
use super::*;

pub struct Calc;

#[async_trait]
impl Command for Calc {
    fn command(&self) -> &'static str {
        "="
    }
    fn match_type(&self) -> MatchType {
        MatchType::StartsWith
    }
    fn permission(&self) -> Permission {
        Permission::BotOwner
    }
    fn dm(&self) -> bool {
        true
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        // "=1 + 1" のように空白を入れた式も、1 つの式として扱う
        let input = args.join("").replace('=', "");
        if input.is_empty() {
            ctx.say_embed(embed(colors::RED, "使用方法: =<計算式>\n=1+1")).await;
            return;
        }
        match crate::utils::calc_engine::calculate(&input) {
            Some(result) => ctx.say(format!("結果: **{result}**")).await,
            None => ctx.say("計算できませんでした。").await,
        };
    }
}
