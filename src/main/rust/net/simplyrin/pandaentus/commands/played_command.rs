use crate::classes::base_command::Command;
use crate::classes::panda_message_event::{slash_args, Ctx};
use crate::utils::util::{self, colors};
use async_trait::async_trait;
use chrono::Local;
use serenity::all::*;
use std::collections::HashMap;

/// ランキングに出す件数
const RANKING_SIZE: usize = 10;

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
        Some(
            CreateCommand::new("played").description("プレイしているゲームのプレイ時間記録を管理").add_option(
                CreateCommandOption::new(CommandOptionType::String, "操作", "表示する内容・設定")
                    .required(false)
                    .add_string_choice("サーバーのランキング", "ranking")
                    .add_string_choice("記録を有効にする", "enable")
                    .add_string_choice("記録を無効にする", "disable"),
            ),
        )
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        let args = slash_args(ctx, args, &["操作"]);
        let app = &ctx.app;
        let name = if ctx.is_slash() { "/played".to_string() } else { args.first().cloned().unwrap_or_default() };
        let enabled_path = format!("Guild.{}.{}.IsEnabledActivity", ctx.guild_id.get(), ctx.user.id.get());
        if let Some(sub) = args.get(1) {
            match sub.to_lowercase().as_str() {
                "enable" => {
                    app.data.set(&enabled_path, true);
                    app.data.save_if_dirty();
                    ctx.say("ゲームプレイ記録を **有効** にしました。").await;
                    return;
                }
                "disable" => {
                    app.data.set(&enabled_path, false);
                    app.data.save_if_dirty();
                    ctx.say("ゲームプレイ記録を **無効** にしました。").await;
                    return;
                }
                "ranking" | "rank" | "top" => {
                    ranking(ctx).await;
                    return;
                }
                _ => {}
            }
        }
        if app.data.get_bool(&enabled_path, false) {
            // 記録表示
            let base_key = format!("Guild.{}.{}.Game", ctx.guild_id.get(), ctx.user.id.get());
            let mut games: Vec<(String, i64)> = app.activity.keys(&base_key).into_iter().map(|key| (crate::listeners::activity_listener::decode_game_key(&key), app.activity.get_i64(&format!("{base_key}.{key}"), 0))).collect();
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
            let color = crate::tools::image_color::from_url(&app.http_client, &avatar).await;
            embed = embed.colour(Colour::new(color.map(|c| c.as_u32()).unwrap_or(colors::WHITE)));
            embed = embed.footer(CreateEmbedFooter::new(format!("'{name} disable' で記録をオフ、'{name} ranking' でサーバーのランキングを表示します。")));
            ctx.say_embed(embed).await;
            return;
        }
        ctx.say_embed(CreateEmbed::new().colour(Colour::new(colors::RED)).description(format!("あなたのゲームプレイ記録は現在無効に設定されています。有効にするには、`{name} enable` と入力してください。"))).await;
    }
}

/// サーバー全体のゲーム記録の集計
#[derive(Default)]
struct Ranking {
    /// ゲームごとの (合計時間 [分], プレイした人数)
    games: HashMap<String, (i64, usize)>,
    /// ユーザーごとの合計時間 [分]
    players: Vec<(UserId, i64)>,
}

/// 記録が有効で、まだサーバーにいるユーザーの記録を集計する
fn collect(ctx: &Ctx) -> Ranking {
    let app = &ctx.app;
    let guild = ctx.guild_id.get();
    let members: Vec<UserId> = ctx.sctx.cache.guild(ctx.guild_id).map(|g| g.members.keys().copied().collect()).unwrap_or_default();
    let mut ranking = Ranking::default();
    for user in app.activity.keys(&format!("Guild.{guild}")) {
        let Some(user_id) = user.parse::<u64>().ok().filter(|id| *id != 0).map(UserId::new) else { continue };
        if !members.contains(&user_id) || !app.data.get_bool(&format!("Guild.{guild}.{user}.IsEnabledActivity"), false) {
            continue;
        }
        let base_key = format!("Guild.{guild}.{user}.Game");
        let mut total = 0;
        for key in app.activity.keys(&base_key) {
            let minutes = app.activity.get_i64(&format!("{base_key}.{key}"), 0);
            if minutes <= 0 {
                continue;
            }
            total += minutes;
            let entry = ranking.games.entry(crate::listeners::activity_listener::decode_game_key(&key)).or_default();
            entry.0 += minutes;
            entry.1 += 1;
        }
        if total > 0 {
            ranking.players.push((user_id, total));
        }
    }
    ranking
}

/// 分を「12時間34分」の形式にする
fn minutes_text(minutes: i64) -> String {
    let (hours, minutes) = (minutes / 60, minutes % 60);
    if hours > 0 {
        format!("{hours}時間{minutes}分")
    } else {
        format!("{minutes}分")
    }
}

/// Embed の文字数制限 (1 項目 1024 文字) に収まるよう、長いゲーム名は省略する
fn short(name: &str) -> String {
    const MAX: usize = 40;
    if name.chars().count() > MAX {
        format!("{}…", name.chars().take(MAX).collect::<String>())
    } else {
        name.to_string()
    }
}

fn medal(rank: usize) -> String {
    match rank {
        1 => "🥇".to_string(),
        2 => "🥈".to_string(),
        3 => "🥉".to_string(),
        _ => format!("**{rank}.**"),
    }
}

async fn ranking(ctx: &Ctx) {
    let ranking = collect(ctx);
    if ranking.players.is_empty() {
        ctx.say_embed(CreateEmbed::new().colour(Colour::new(colors::RED)).description("このサーバーにはまだゲームの記録がありません。")).await;
        return;
    }
    let mut games: Vec<(String, (i64, usize))> = ranking.games.into_iter().collect();
    games.sort_by(|a, b| b.1 .0.cmp(&a.1 .0).then(a.0.cmp(&b.0)));
    let games_text: Vec<String> = games.iter().take(RANKING_SIZE).enumerate().map(|(i, (game, (minutes, count)))| format!("{} {} — {} ({count}人)", medal(i + 1), short(game), minutes_text(*minutes))).collect();
    let mut players = ranking.players;
    players.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let players_text: Vec<String> = players.iter().take(RANKING_SIZE).enumerate().map(|(i, (user, minutes))| format!("{} <@{}> — {}", medal(i + 1), user.get(), minutes_text(*minutes))).collect();
    let guild_name = ctx.sctx.cache.guild(ctx.guild_id).map(|g| g.name.clone()).unwrap_or_default();
    let embed = CreateEmbed::new()
        .colour(Colour::new(colors::ORANGE))
        .title(format!("🎮 {guild_name} のゲームランキング"))
        .field("よく遊ばれているゲーム", games_text.join("\n"), false)
        .field("プレイ時間が長い人", players_text.join("\n"), false)
        .footer(CreateEmbedFooter::new(format!("記録を有効にしている {} 人の合計", players.len())));
    ctx.say_embed(embed).await;
}
