use crate::command::Command;
use crate::ctx::Ctx;
use crate::util::colors;
use async_trait::async_trait;
use serenity::all::*;

pub struct Ojichat;

#[async_trait]
impl Command for Ojichat {
    fn command(&self) -> &'static str {
        "!ojichat"
    }
    fn description(&self) -> Option<&'static str> {
        Some("おじさん構文を生成")
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(
            CreateCommand::new("ojichat")
                .description("おじさん構文を生成")
                .add_option(CreateCommandOption::new(CommandOptionType::String, "名前", "指定した名前でおじさん構文を生成します。").required(false))
                .add_option(CreateCommandOption::new(CommandOptionType::Number, "絵文字数", "絵文字数を指定。デフォルト: 4").required(false))
                .add_option(CreateCommandOption::new(CommandOptionType::Number, "句読点レベル", "句読点レベルを指定。デフォルト: 0").required(false)),
        )
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        let arguments: Vec<String> = if ctx.is_slash() {
            let number = |name: &str, default: i64| ctx.slash_option(name).and_then(|s| s.parse::<f64>().ok()).map(|f| f as i64).unwrap_or(default).to_string();
            vec!["!ojichat".into(), ctx.slash_option("名前").unwrap_or_default(), number("絵文字数", 4), number("句読点レベル", 0)]
        } else {
            args.to_vec()
        };
        let mut name = arguments.iter().skip(1).cloned().collect::<Vec<_>>().join(" ").trim().to_string();
        let mut normal_text = false;
        if name.contains("-normal") || name.contains("-n") {
            normal_text = true;
            name = name.replace("-normal", "").replace("-n", "");
        }
        let emoji_num = arguments.get(2).and_then(|s| s.parse::<usize>().ok()).unwrap_or(4);
        let level = arguments.get(3).and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
        let result = ::ojichat::generate(Some(name.trim()).filter(|n| !n.is_empty()), emoji_num, level);
        let embed = CreateEmbed::new().colour(Colour::new(colors::GREEN)).description(&result);
        if ctx.is_slash() || !normal_text {
            ctx.say_embed(embed).await;
        } else {
            ctx.say(result).await;
        }
    }
}
