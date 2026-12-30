use crate::classes::base_command::Command;
use crate::classes::panda_message_event::Ctx;
use crate::utils::util::{colors, BOT_USER_AGENT};
use async_trait::async_trait;
use serenity::all::*;
use std::time::Duration;
use crate::classes::panda_message_event::{slash_args, usage};

pub struct TextGen;

#[async_trait]
impl Command for TextGen {
    fn command(&self) -> &'static str {
        "!textgen"
    }
    fn description(&self) -> Option<&'static str> {
        Some("テキストの画像を作成")
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("textgen").description("テキストの画像を作成").add_option(CreateCommandOption::new(CommandOptionType::String, "テキスト", "画像にするテキスト").required(true)))
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        let args = &slash_args(ctx, args, &["テキスト"]);
        if args.len() <= 1 {
            ctx.say_embed(CreateEmbed::new().colour(Colour::new(colors::RED)).description(usage(args, "<テキスト>"))).await;
            return;
        }
        let text = urlencoding::encode(&args[1]).into_owned();
        let body = format!("LogoID=39&Text={text}&FontSize=70&Color1_color=23320000&Integer5=3&Integer7=0&Integer8=0&Integer14_color=#23000000^&Integer6=95&Integer9=0&Integer13=on&Integer12=on&FileFormat=6&BackgroundColor_color=#23FFFFFF");
        let response = ctx
            .app
            .http_client
            .post("https://ja.cooltext.com/PostChange")
            .header("origin", "https://ja.cooltext.com")
            .header("accept-language", "ja-JP,ja;q=0.9,en;q=0.8,zh-CN;q=0.7,zh;q=0.6")
            .header("user-agent", BOT_USER_AGENT)
            .header("content-type", "application/x-www-form-urlencoded; charset=UTF-8")
            .header("accept", "*/*")
            .header("referer", "https://ja.cooltext.com/Logo-Design-Particle")
            .header("x-requested-with", "XMLHttpRequest")
            .timeout(Duration::from_secs(30))
            .body(body)
            .send()
            .await;
        let location = match response {
            Ok(r) => r.json::<serde_json::Value>().await.ok().and_then(|v| v.get("renderLocation").and_then(|l| l.as_str().map(String::from))),
            Err(e) => {
                tracing::warn!("[TextGen] {e}");
                None
            }
        };
        match location {
            Some(url) => {
                ctx.say_embed(CreateEmbed::new().colour(Colour::new(colors::GREEN)).description("Image generated!").image(url)).await;
            }
            None => {
                ctx.say_embed(CreateEmbed::new().colour(Colour::new(colors::RED)).description("画像の生成に失敗しました。")).await;
            }
        }
    }
}
