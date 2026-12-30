//! 投票 (`!poll`)。

use crate::classes::base_command::Command;
use crate::classes::panda_message_event::Ctx;
use crate::utils::util::colors;
use async_trait::async_trait;
use serenity::all::*;
use std::sync::Arc;


pub fn commands() -> Vec<Arc<dyn Command>> {
    vec![
        Arc::new(Poll),
    ]
}

/// 投票アイテムの最大数 (スラッシュコマンド)
const MAX_OPTIONS: usize = 20;

/// 投票として使用できるアイテムの最大数
const MAX_ITEMS: usize = 6;

fn pool_reaction(i: usize) -> &'static str {
    match i {
        1 => "1\u{20e3}",
        2 => "2\u{20e3}",
        3 => "3\u{20e3}",
        4 => "4\u{20e3}",
        5 => "5\u{20e3}",
        6 => "6\u{20e3}",
        _ => "🔄",
    }
}

fn pool_item(app: &crate::app::App, key: &str) -> String {
    let lower = key.to_lowercase().trim().to_string();
    match app.pool.get_string(&lower) {
        Some(v) if !v.is_empty() => v,
        _ => lower,
    }
}

pub struct Poll;

#[async_trait]
impl Command for Poll {
    fn command(&self) -> &'static str {
        "!poll"
    }
    fn aliases(&self) -> &'static [&'static str] {
        &["!pool"]
    }
    fn description(&self) -> Option<&'static str> {
        Some("投票用プールメッセージを作成")
    }
    fn slash(&self) -> Option<CreateCommand> {
        let mut command = CreateCommand::new("pool").description("投票用プールメッセージを作成");
        command = command.add_option(CreateCommandOption::new(CommandOptionType::String, "1", "1個目のアイテム").required(true));
        command = command.add_option(CreateCommandOption::new(CommandOptionType::String, "2", "2個目のアイテム").required(true));
        for i in 3..=MAX_OPTIONS {
            command = command.add_option(CreateCommandOption::new(CommandOptionType::String, i.to_string(), format!("{i}個目のアイテム")).required(false));
        }
        Some(command)
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        let app = &ctx.app;
        // 未指定のアイテムは None
        let arguments: Vec<Option<String>> = if ctx.is_slash() {
            std::iter::once(Some("!poll".to_string())).chain((1..=MAX_OPTIONS).map(|i| ctx.slash_option(&i.to_string()))).collect()
        } else {
            args.iter().cloned().map(Some).collect()
        };
        if arguments.len() > 1 {
            if app.is_bot_owner(ctx.user.id) && arguments.len() > 3 && arguments[1].as_deref().map(|s| s.eq_ignore_ascii_case("set")).unwrap_or(false) {
                let key = arguments[2].clone().unwrap_or_default();
                let game = arguments[3..].iter().flatten().cloned().collect::<Vec<_>>().join(" ").trim().to_string();
                let trimmed = key.trim().to_lowercase();
                app.pool.set(&trimmed, game.clone());
                app.pool.save_if_dirty();
                ctx.say_embed(CreateEmbed::new().colour(Colour::new(colors::GREEN)).description(format!("`{key}` を `{game}` として覚えました。"))).await;
                return;
            }
            let mut embed = CreateEmbed::new();
            let mut size = 0;
            for (i, item) in arguments.iter().enumerate().skip(1) {
                if i > MAX_ITEMS {
                    break;
                }
                size = i;
                let Some(item) = item else { continue };
                embed = embed.field(i.to_string(), pool_item(app, item), true);
            }
            embed = embed.colour(Colour::new(colors::GREEN)).description("投票が開始されました。");
            let Some(message) = ctx.say_embed(embed).await else { return };
            for i in 1..=size {
                let value = pool_reaction(i);
                tracing::info!("Add: {value}");
                let _ = message.react(ctx.http(), ReactionType::Unicode(value.to_string())).await;
            }
            return;
        }
        ctx.say_embed(CreateEmbed::new().colour(Colour::new(colors::RED)).description(format!("使用方法: {} <1> <2> <3>... (最大: {MAX_ITEMS})", args.first().cloned().unwrap_or_default()))).await;
    }
}
