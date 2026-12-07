//! ミニゲーム (アキネーター / ワードウルフ) のコマンド。

use crate::command::Command;
use crate::ctx::Ctx;
use crate::games::wordwolf;
use crate::util;
use async_trait::async_trait;
use serenity::all::*;
use std::sync::Arc;

pub fn commands() -> Vec<Arc<dyn Command>> {
    vec![Arc::new(Akinator), Arc::new(WordWolf)]
}

struct Akinator;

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

struct WordWolf;

#[async_trait]
impl Command for WordWolf {
    fn command(&self) -> &'static str {
        "!wordwolf"
    }
    fn description(&self) -> Option<&'static str> {
        Some("ワードウルフゲームに接続")
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(
            CreateCommand::new("wordwolf")
                .description("ワードウルフゲームに接続")
                .add_option(CreateCommandOption::new(CommandOptionType::Integer, "人狼の人数", "人狼の人数を入力").required(true))
                .add_option(CreateCommandOption::new(CommandOptionType::String, "時間", "話し合いの時間を指定 (分:秒, HH:ss)").required(true))
                .add_option(CreateCommandOption::new(CommandOptionType::String, "テーマ", "選ばれるお題のテーマを指定 (入力しなければランダム)").required(false)),
        )
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        let app = &ctx.app;
        let arguments: Vec<String> = if ctx.is_slash() {
            let mut v = vec!["!wordwolf".to_string(), ctx.slash_option("人狼の人数").unwrap_or_default(), ctx.slash_option("時間").unwrap_or_default()];
            if let Some(theme) = ctx.slash_option("テーマ") {
                v.push(theme);
            }
            v
        } else {
            args.to_vec()
        };
        let registry = &app.game.wordwolf;
        if arguments.len() > 1 && arguments[1].eq_ignore_ascii_case("start") {
            match registry.get_by_channel(ctx.channel_id) {
                Some(game) => {
                    if !game.start(app).await {
                        ctx.say("ゲームは既に開始されています。").await;
                    }
                }
                None => {
                    ctx.say("このチャンネルで開始を予定しているゲームを見つけることができませんでした。\n!wordwolf コマンドを使用してゲームの開始を予約してください。").await;
                }
            }
            return;
        }
        if arguments.len() > 2 {
            let theme = arguments.get(3).map(|s| s.as_str());
            let wolfs = arguments[1].parse::<usize>().ok();
            let time = util::mmss_to_seconds(&arguments[2]);
            let (Some(wolfs), Some(time)) = (wolfs, time) else {
                ctx.say("値は数字で入力してください。").await;
                return;
            };
            if registry.get_by_channel(ctx.channel_id).is_some() {
                ctx.say("既に開始されているゲームがあります。").await;
                return;
            }
            let game = match registry.create(ctx.guild_id, ctx.channel_id, wolfs, time, theme) {
                Ok(g) => g,
                Err(e) => {
                    ctx.say(e).await;
                    return;
                }
            };
            let Some(message) = ctx.say(format!("ワードウルフのプレイヤー募集をします。\n参加したいユーザーはリアクション 👌 を押して待機してください。 ({})", game.game_id)).await else {
                registry.remove(&game.game_id);
                return;
            };
            game.set_recruit_message(message.id);
            let _ = message.react(ctx.http(), ReactionType::Unicode("👌".into())).await;
            return;
        }
        let themes = wordwolf::theme_names().into_iter().map(|n| format!("{n}\n")).collect::<String>();
        let name = arguments.first().cloned().unwrap_or_default();
        ctx.say(format!("{name} <ワードウルフの人数> <時間 (分:秒)> <トークテーマ, 入力しなければランダム>\n開始するには `{name} start` と入力してください。\n```テーマ:\n{themes}```")).await;
    }
}
