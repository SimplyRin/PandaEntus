//! だれでも使える基本のコマンド。

use crate::command::{Command, MatchType};
use crate::ctx::Ctx;
use crate::util::{self, colors};
use async_trait::async_trait;
use chrono::{DateTime, Local};
use serenity::all::*;
use std::sync::Arc;

pub fn commands() -> Vec<Arc<dyn Command>> {
    vec![
        Arc::new(Same),
        Arc::new(Yoshi),
        Arc::new(Dab),
        Arc::new(Outen),
        Arc::new(AmazonUrl),
        Arc::new(Server),
        Arc::new(Profile),
        Arc::new(Icon),
        Arc::new(Vanish),
        Arc::new(Uptime),
        Arc::new(VersionLegacy),
        Arc::new(Version),
        Arc::new(Played),
        Arc::new(Poll),
        Arc::new(Ojichat),
    ]
}

fn colour(c: u32) -> Colour {
    Colour::new(c)
}

fn arg_or_slash(ctx: &Ctx, args: &[String], name: &str, command: &str) -> Vec<String> {
    if ctx.is_slash() {
        vec![command.to_string(), ctx.slash_option(name).unwrap_or_else(|| ctx.user.id.get().to_string())]
    } else {
        args.to_vec()
    }
}

/// `yyyy/MM/dd` (ローカルタイムゾーン)
fn date_text(time: Timestamp) -> String {
    let local: DateTime<Local> = DateTime::from_timestamp(time.unix_timestamp(), 0).unwrap_or_default().with_timezone(&Local);
    local.format("%Y/%m/%d").to_string()
}

struct Same;

#[async_trait]
impl Command for Same {
    fn command(&self) -> &'static str {
        "!same"
    }
    fn description(&self) -> Option<&'static str> {
        Some("驚かせましょう！")
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("same").description("驚かせましょう！"))
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        ctx.say("https://api.rin.pink/pandaentus/same.jpg").await;
    }
}

struct Yoshi;

#[async_trait]
impl Command for Yoshi {
    fn command(&self) -> &'static str {
        "!yoshi"
    }
    fn description(&self) -> Option<&'static str> {
        Some("ヨシ！")
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("yoshi").description("ヨシ！"))
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        ctx.say("https://api.rin.pink/pandaentus/yoshi.png").await;
    }
}

struct Dab;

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

struct Outen;

#[async_trait]
impl Command for Outen {
    fn command(&self) -> &'static str {
        "横転"
    }
    fn aliases(&self) -> &'static [&'static str] {
        &["!outen"]
    }
    fn description(&self) -> Option<&'static str> {
        Some("おうてん")
    }
    fn match_type(&self) -> MatchType {
        MatchType::Contains
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("outen").description("おうてん"))
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        use rand::Rng;
        let max = ctx.app.data.get_i64("OutenMaster", 3).max(1);
        let random = rand::rng().random_range(1..=max);
        ctx.say(format!("https://api.rin.pink/pandaentus/{random}.jpg")).await;
    }
}

struct AmazonUrl;

#[async_trait]
impl Command for AmazonUrl {
    fn command(&self) -> &'static str {
        "https://www.amazon.co.jp/"
    }
    fn match_type(&self) -> MatchType {
        MatchType::StartsWith
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        let Some(url) = args.first() else { return };
        for a in ["/dp/", "/ASIN/", "/product/"] {
            if url.contains(a) {
                let id = url.split(a).nth(1).unwrap_or("").split('/').next().unwrap_or("").split('?').next().unwrap_or("");
                ctx.say(format!("https://www.amazon.co.jp/dp/{id}?tag=pndesports-22 (アフィリエイトリンク)")).await;
                return;
            }
        }
    }
}

struct Server;

#[async_trait]
impl Command for Server {
    fn command(&self) -> &'static str {
        "!server"
    }
    fn description(&self) -> Option<&'static str> {
        Some("サーバーの作成日を表示")
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("server").description("サーバーの作成日を表示"))
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        let embed = CreateEmbed::new().colour(colour(colors::ORANGE)).field("サーバー作成日", date_text(ctx.guild_id.created_at()), true);
        ctx.say_embed(embed).await;
    }
}

struct Profile;

#[async_trait]
impl Command for Profile {
    fn command(&self) -> &'static str {
        "!profile"
    }
    fn description(&self) -> Option<&'static str> {
        Some("あなたのアカウント作成日を表示")
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("profile").description("あなたのアカウント作成日を表示").add_option(CreateCommandOption::new(CommandOptionType::User, "ユーザー", "指定したユーザーのアカウント作成日を確認").required(false)))
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        let arguments = arg_or_slash(ctx, args, "ユーザー", "!profile");
        let mut target = ctx.user.id;
        if arguments.len() > 1 {
            // 数値以外の ID など、取得できなかった場合は実行者自身の情報を表示する
            if let Some(id) = util::parse_user_id(&arguments[1]) {
                if let Some(id) = crate::util::user_id(id) {
                    if ctx.sctx.cache.guild(ctx.guild_id).map(|g| g.members.contains_key(&id)).unwrap_or(false) {
                        target = id;
                    }
                }
            }
        }
        let info = ctx.sctx.cache.guild(ctx.guild_id).and_then(|g| g.members.get(&target).map(|m| (m.display_name().to_string(), m.user.id.created_at())));
        let (name, created) = info.unwrap_or_else(|| (ctx.member_name.clone(), ctx.user.id.created_at()));
        let embed = CreateEmbed::new().colour(colour(colors::ORANGE)).field("アカウント名", name, false).field("アカウント作成日", date_text(created), false);
        ctx.say_embed(embed).await;
    }
}

struct Icon;

#[async_trait]
impl Command for Icon {
    fn command(&self) -> &'static str {
        "!icon"
    }
    fn description(&self) -> Option<&'static str> {
        Some("アカウントのアイコンを表示")
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("icon").description("アカウントのアイコンを表示").add_option(CreateCommandOption::new(CommandOptionType::User, "ユーザー", "指定したユーザーのアイコンを表示").required(true)))
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        let arguments = arg_or_slash(ctx, args, "ユーザー", "!icon");
        if arguments.len() > 1 {
            let url = util::parse_user_id(&arguments[1]).and_then(crate::util::user_id).and_then(|id| ctx.sctx.cache.guild(ctx.guild_id).and_then(|g| g.members.get(&id).map(|m| m.user.face())));
            match url {
                Some(url) => ctx.say(url).await,
                None => ctx.say("ユーザーが見つかりませんでした。").await,
            };
            return;
        }
        ctx.say("使用方法: !icon <ユーザーID|メンション>").await;
    }
}

struct Vanish;

#[async_trait]
impl Command for Vanish {
    fn command(&self) -> &'static str {
        "!vanish"
    }
    fn description(&self) -> Option<&'static str> {
        Some("通話ログ一覧から自分を表示しないように")
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("vanish").description("通話ログ一覧から自分を表示しないように"))
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        let mut user = ctx.user.id;
        // Bot オーナーは他のユーザーを指定できる
        if args.len() > 1 && ctx.app.is_bot_owner(ctx.user.id) {
            if let Some(id) = util::parse_user_id(&args[1]).and_then(crate::util::user_id) {
                if ctx.sctx.cache.guild(ctx.guild_id).map(|g| g.members.contains_key(&id)).unwrap_or(false) {
                    user = id;
                }
            }
        }
        let path = format!("User.{}.{}.Vanish", user.get(), ctx.guild_id.get());
        let value = !ctx.app.data.get_bool(&path, false);
        ctx.app.data.set(&path, value);
        let embed = CreateEmbed::new().colour(colour(colors::GRAY)).description(format!("通話ログ表示: {}.", if value { "オフ" } else { "オン" }));
        ctx.say_embed(embed).await;
    }
}

struct Uptime;

#[async_trait]
impl Command for Uptime {
    fn command(&self) -> &'static str {
        "!uptime"
    }
    fn description(&self) -> Option<&'static str> {
        Some("Bot の起動時間を確認")
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("uptime").description("Bot の起動時間を確認").add_option(CreateCommandOption::new(CommandOptionType::User, "ユーザー", "指定したユーザーの通話時間を確認").required(false)))
    }
    async fn execute(&self, ctx: &Ctx, args: &[String]) {
        let app = &ctx.app;
        if app.config.get_bool("Disable", false) {
            ctx.error_embed("この機能は現在一時的に無効にされています。").await;
            return;
        }
        let arguments = arg_or_slash(ctx, args, "ユーザー", "!uptime");
        if arguments.len() > 1 {
            let id = util::parse_user_id(&arguments[1]).unwrap_or(ctx.user.id.get());
            let in_voice = ctx.sctx.cache.guild(ctx.guild_id).map(|g| g.voice_states.get(&UserId::new(id)).and_then(|v| v.channel_id).is_some()).unwrap_or(false);
            if !in_voice || !app.time_manager.is_joined(id) {
                ctx.error_embed("このユーザーは現在通話していません。").await;
                return;
            }
            let embed = CreateEmbed::new()
                .colour(colour(colors::GREEN))
                .author(CreateEmbedAuthor::new(&ctx.member_name).url(ctx.user.face()).icon_url(ctx.user.face()))
                .field("参加時間", app.time_manager.joined_time(id), true)
                .field("通話時間", app.time_manager.current_time(id), true);
            ctx.say_embed(embed).await;
            return;
        }
        let created = ctx.sctx.cache.guild(ctx.guild_id).and_then(|g| {
            let category = crate::guildx::voice_category(&g)?;
            let channels = crate::guildx::category_voice_channels(&g, category);
            // General-2 チャンネルの作成日時
            channels.get(1).map(|c| c.id.created_at())
        });
        let Some(created) = created else {
            ctx.say_embed(CreateEmbed::new().description("現在通話していません。").colour(colour(colors::GREEN))).await;
            return;
        };
        let time = DateTime::from_timestamp(created.unix_timestamp(), 0).unwrap_or_default().with_timezone(&Local);
        ctx.say_embed(CreateEmbed::new().colour(colour(colors::GREEN)).field("グループ合計通話時間", util::uptime_text(time), false)).await;
    }
}

/// サーバー (OS) が起動してからの時間
pub fn system_uptime_text() -> String {
    let seconds = sysinfo::System::uptime();
    let days = seconds / 86400;
    let hours = seconds % 86400 / 3600;
    let minutes = seconds % 3600 / 60;
    let mut parts = Vec::new();
    if days > 0 {
        parts.push(format!("{days}日"));
    }
    if hours > 0 {
        parts.push(format!("{hours}時間"));
    }
    parts.push(format!("{minutes}分"));
    parts.join(" ")
}

struct VersionLegacy;

#[async_trait]
impl Command for VersionLegacy {
    fn command(&self) -> &'static str {
        "!version_legacy"
    }
    fn description(&self) -> Option<&'static str> {
        Some("PandaEntus のバージョンを確認")
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        let embed = CreateEmbed::new().colour(colour(colors::GREEN)).field("Version:", crate::version::BUILD_TIME, true).field("Server uptime", system_uptime_text(), true);
        ctx.say_embed(embed).await;
    }
}

struct Version;

#[async_trait]
impl Command for Version {
    fn command(&self) -> &'static str {
        "!version"
    }
    fn aliases(&self) -> &'static [&'static str] {
        &["!stats"]
    }
    fn description(&self) -> Option<&'static str> {
        Some("Bot の詳細情報を表示")
    }
    fn slash(&self) -> Option<CreateCommand> {
        Some(CreateCommand::new("version").description("Bot の詳細情報を表示"))
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        use crate::version::*;
        let app = &ctx.app;
        let (total, available, process) = tokio::task::spawn_blocking(|| {
            let mut system = sysinfo::System::new();
            system.refresh_memory();
            let pid = sysinfo::get_current_pid().ok();
            let process = pid.and_then(|pid| {
                system.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[pid]), true);
                system.process(pid).map(|p| p.memory())
            });
            (system.total_memory(), system.available_memory(), process.unwrap_or(0))
        })
        .await
        .unwrap_or((0, 0, 0));
        let (guilds, text_channels, voice_channels, users) = {
            let cache = &ctx.sctx.cache;
            let mut text = 0;
            let mut voice = 0;
            for id in cache.guilds() {
                if let Some(g) = cache.guild(id) {
                    text += g.channels.values().filter(|c| c.kind == ChannelType::Text).count();
                    voice += g.channels.values().filter(|c| c.kind == ChannelType::Voice).count();
                }
            }
            (cache.guilds().len(), text, voice, cache.user_count())
        };
        let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
        let mut message = String::from("```");
        message += &format!("PandaEntus 起動日: {}\n", app.startup.format("%Y/%m/%d %H:%M:%S"));
        message += &format!("PandaEntus 稼働日: {}\n\n", util::uptime_text(app.startup));
        message += &format!("サーバー起動日: {}\n", system_uptime_text());
        message += &format!("利用可能コア数: {cores}\n\n");
        message += "メモリ空き状態:\n";
        message += &format!("  空き状態: {}\n", util::format_size(available as f64));
        message += &format!("  使用容量: {}\n", util::format_size(process as f64));
        message += &format!("  最大容量: {}\n\n", util::format_size(total as f64));
        message += "サーバー情報:\n";
        message += &format!("  サーバー数: {guilds}\n");
        message += &format!("  テキストチャンネル数: {text_channels}\n");
        message += &format!("  ボイスチャンネル数: {voice_channels}\n");
        message += &format!("  ユーザー数: {users}\n\n");
        message += "バージョン情報:\n";
        message += &format!("  Rust: {}\n", RUSTC_VERSION.trim_start_matches("rustc "));
        message += &format!("  PandaEntus: {VERSION}, Build Time: {BUILD_TIME}, Git: {}\n", if GIT_SHA.is_empty() { "unknown" } else { GIT_SHA });
        message += &format!("  serenity: {SERENITY_VERSION}\n");
        message += &format!("  songbird: {SONGBIRD_VERSION}");
        message += "```";
        ctx.say(message).await;
    }
}

struct Played;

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
            let mut games: Vec<(String, i64)> = app.activity.keys(&base_key).into_iter().map(|key| (crate::listeners::activity::decode_game_key(&key), app.activity.get_i64(&format!("{base_key}.{key}"), 0))).collect();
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
            let color = crate::imagecolor::from_url(&app.http_client, &avatar).await;
            embed = embed.colour(colour(color.map(|c| c.as_u32()).unwrap_or(colors::WHITE)));
            embed = embed.footer(CreateEmbedFooter::new(format!("'{name} disable' で記録をオフにできます。")));
            ctx.say_embed(embed).await;
            return;
        }
        ctx.say_embed(CreateEmbed::new().colour(colour(colors::RED)).description(format!("あなたのゲームプレイ記録は現在無効に設定されています。有効にするには、`{name} enable` と入力してください。"))).await;
    }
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

struct Poll;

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
                ctx.say_embed(CreateEmbed::new().colour(colour(colors::GREEN)).description(format!("`{key}` を `{game}` として覚えました。"))).await;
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
            embed = embed.colour(colour(colors::GREEN)).description("投票が開始されました。");
            let Some(message) = ctx.say_embed(embed).await else { return };
            for i in 1..=size {
                let value = pool_reaction(i);
                tracing::info!("Add: {value}");
                let _ = message.react(ctx.http(), ReactionType::Unicode(value.to_string())).await;
            }
            return;
        }
        ctx.say_embed(CreateEmbed::new().colour(colour(colors::RED)).description(format!("使用方法: {} <1> <2> <3>... (最大: {MAX_ITEMS})", args.first().cloned().unwrap_or_default()))).await;
    }
}

struct Ojichat;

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
        let result = crate::ojichat::generate(Some(name.trim()).filter(|n| !n.is_empty()), emoji_num, level);
        let embed = CreateEmbed::new().colour(colour(colors::GREEN)).description(&result);
        if ctx.is_slash() || !normal_text {
            ctx.say_embed(embed).await;
        } else {
            ctx.say(result).await;
        }
    }
}
