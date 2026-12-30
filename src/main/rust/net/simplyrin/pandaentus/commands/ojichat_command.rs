use crate::classes::base_command::Command;
use crate::classes::panda_message_event::Ctx;
use crate::utils::util::colors;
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
        let number = |value: Option<&String>, default: usize| value.and_then(|s| s.parse::<f64>().ok()).filter(|f| *f >= 0.0).map(|f| f as usize).unwrap_or(default);
        // 名前・絵文字数・句読点レベルを別々に取る (名前に数字の引数がつながらないように)
        let (name, emoji_num, level, normal_text) = if ctx.is_slash() {
            let name = ctx.slash_option("名前").unwrap_or_default();
            (name, number(ctx.slash_option("絵文字数").as_ref(), 4), number(ctx.slash_option("句読点レベル").as_ref(), 0), false)
        } else {
            // !ojichat [名前] [絵文字数] [句読点レベル]。名前は空白を含んでもよく、末尾の数字 (最大 2 つ) を絵文字数・句読点レベルとして扱う。
            // -n / -normal を付けると埋め込みではなく普通の文章で返す
            let normal_text = args.iter().skip(1).any(|a| a == "-n" || a == "-normal");
            let mut rest: Vec<&String> = args.iter().skip(1).filter(|a| *a != "-n" && *a != "-normal").collect();
            let mut numbers: Vec<&String> = Vec::new();
            while numbers.len() < 2 && rest.len() > 1 && rest.last().is_some_and(|a| a.parse::<f64>().is_ok()) {
                if let Some(n) = rest.pop() {
                    numbers.insert(0, n);
                }
            }
            let name = rest.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(" ");
            (name, number(numbers.first().copied(), 4), number(numbers.get(1).copied(), 0), normal_text)
        };
        let result = ::ojichat::generate(Some(name.trim()).filter(|n| !n.is_empty()), emoji_num, level);
        let embed = CreateEmbed::new().colour(Colour::new(colors::GREEN)).description(&result);
        if normal_text {
            ctx.say(result).await;
        } else {
            ctx.say_embed(embed).await;
        }
    }
}
