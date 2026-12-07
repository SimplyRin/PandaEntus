use crate::command::Command;
use crate::ctx::Ctx;
use crate::util::{self, colors};
use async_trait::async_trait;
use chrono::Local;
use serenity::all::*;

pub struct Played;

#[async_trait]
impl Command for Played {
    fn command(&self) -> &'static str {
        "!played"
    }
    fn aliases(&self) -> &'static [&'static str] {
        &["t!played"]
    }
    fn description(&self) -> Option<&'static str> {
        Some("プレイしているゲームのプレイ時間記録を管理")
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("played").description("プレイしているゲームのプレイ時間記録を管理"))
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        let app = &ctx.app;
        let enabled_path = format!("Guild.{}.{}.IsEnabledActivity", ctx.guild_id.get(), ctx.user.id.get());
        if args.len() > 1 {
            if args[1].eq_ignore_ascii_case("enable") {
                app.data.set(&enabled_path, true);
                app.data.save_if_dirty();
                ctx.say("ゲームプレイ記録を **有効** にしました。").await;
                return;
            }
            if args[1].eq_ignore_ascii_case("disable") {
                app.data.set(&enabled_path, false);
                app.data.save_if_dirty();
                ctx.say("ゲームプレイ記録を **無効** にしました。").await;
                return;
            }
        }
        let name = args.first().cloned().unwrap_or_default();
        if app.data.get_bool(&enabled_path, false) {
            // 記録表示
            let base_key = format!("Guild.{}.{}.Game", ctx.guild_id.get(), ctx.user.id.get());
            let mut games: Vec<(String, i64)> = app.activity.keys(&base_key).into_iter().map(|key| (crate::activity::decode_game_key(&key), app.activity.get_i64(&format!("{base_key}.{key}"), 0))).collect();
            // プレイ時間が長い順に上位 5 件
            games.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            let mut embed = CreateEmbed::new();
            for (game, played) in games.into_iter().take(5) {
                let start = Local::now() - chrono::Duration::minutes(played);
                let hours = played / 60;
                let suffix = if hours >= 24 { format!(" ({hours}時間)") } else { String::new() };
                embed = embed.field(game, format!("{}{suffix}", util::uptime_text(start)), false);
            }
            let avatar = ctx.user.static_face();
            embed = embed.author(CreateEmbedAuthor::new(format!("{} のゲーム記録", ctx.member_name)).icon_url(&avatar));
            let color = crate::media::imagecolor::from_url(&app.http_client, &avatar).await;
            embed = embed.colour(Colour::new(color.map(|c| c.as_u32()).unwrap_or(colors::WHITE)));
            embed = embed.footer(CreateEmbedFooter::new(format!("'{name} disable' で記録をオフにできます。")));
            ctx.say_embed(embed).await;
            return;
        }
        ctx.say_embed(CreateEmbed::new().colour(Colour::new(colors::RED)).description(format!("あなたのゲームプレイ記録は現在無効に設定されています。有効にするには、`{name} enable` と入力してください。"))).await;
    }
}
