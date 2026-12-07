//! ワードウルフ。

mod command;

pub use command::WordWolf;

use crate::app::App;
use crate::config::Config;
use crate::util::{format_millis, short_id};
use dashmap::DashMap;
use parking_lot::Mutex;
use rand::seq::{IndexedRandom, SliceRandom};
use serenity::all::*;
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::Arc;
use std::time::Duration;

const THEME_FOLDER: &str = "wordwolf";

/// お題 (市民のお題, 人狼のお題)
#[derive(Clone)]
pub struct Theme {
    pub player: String,
    pub wolf: String,
}

fn theme_files() -> Vec<Config> {
    let Ok(entries) = std::fs::read_dir(THEME_FOLDER) else { return Vec::new() };
    let mut files: Vec<_> = entries.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect();
    files.sort();
    files.into_iter().filter_map(|p| Config::load(p).ok()).collect()
}

/// 保存されているテーマの名前の一覧
pub fn theme_names() -> Vec<String> {
    theme_files().iter().filter_map(|c| c.get_string("name")).collect()
}

fn pick(config: &Config, file: &str) -> Result<Theme, String> {
    let themes = config.get_string_list("themes");
    let line = themes.choose(&mut rand::rng()).ok_or_else(|| format!("テーマの定義が不正です: {file}"))?;
    let mut parts = line.split('|');
    let (Some(a), Some(b)) = (parts.next(), parts.next()) else {
        return Err(format!("テーマの定義が不正です: {file}"));
    };
    Ok(Theme { player: a.to_string(), wolf: b.to_string() })
}

/// テーマを選ぶ。名前を指定しなければ、保存されているファイル全てからランダムに選ぶ
pub fn choose_theme(name: Option<&str>) -> Result<Theme, String> {
    let files = theme_files();
    match name {
        Some(name) => {
            let config = files.iter().rev().find(|c| c.get_string("name").map(|n| n.eq_ignore_ascii_case(name)).unwrap_or(false)).ok_or_else(|| format!("テーマが見つかりません: {name}"))?;
            pick(config, name)
        }
        None => {
            let config = files.choose(&mut rand::rng()).ok_or_else(|| "テーマファイルが見つかりません".to_string())?;
            pick(config, &config.path().to_string_lossy())
        }
    }
}

#[derive(Default)]
struct Inner {
    players: Vec<UserId>,
    wolf_players: Vec<UserId>,
    general_players: Vec<UserId>,
    /// 投票の番号 -> プレイヤー
    vote_map: Vec<(i32, UserId)>,
    names: HashMap<UserId, String>,
    voted: HashMap<UserId, i32>,
    vote_needed: Vec<UserId>,
}

pub struct WordWolfGame {
    pub game_id: String,
    pub guild: GuildId,
    pub channel: ChannelId,
    pub wolfs: usize,
    pub seconds: AtomicI64,
    pub theme: Theme,
    started: AtomicBool,
    ended: AtomicBool,
    vote_reception: AtomicBool,
    recruit_message: Mutex<Option<MessageId>>,
    inner: Mutex<Inner>,
}

#[derive(Default)]
pub struct WordWolfRegistry {
    games: DashMap<String, Arc<WordWolfGame>>,
}

impl WordWolfRegistry {
    pub fn get_by_channel(&self, channel: ChannelId) -> Option<Arc<WordWolfGame>> {
        self.games.iter().map(|e| e.value().clone()).find(|g| g.channel == channel)
    }

    pub fn create(&self, guild: GuildId, channel: ChannelId, wolfs: usize, seconds: i64, theme: Option<&str>) -> Result<Arc<WordWolfGame>, String> {
        let theme = choose_theme(theme)?;
        let game = Arc::new(WordWolfGame {
            game_id: short_id(),
            guild,
            channel,
            wolfs,
            seconds: AtomicI64::new(seconds),
            theme,
            started: AtomicBool::new(false),
            ended: AtomicBool::new(false),
            vote_reception: AtomicBool::new(false),
            recruit_message: Mutex::new(None),
            inner: Mutex::new(Inner::default()),
        });
        self.games.insert(game.game_id.clone(), game.clone());
        Ok(game)
    }

    pub fn remove(&self, id: &str) {
        self.games.remove(id);
    }

    /// 募集メッセージへのリアクション
    pub async fn on_reaction(&self, app: &Arc<App>, reaction: &Reaction) {
        let games: Vec<_> = self.games.iter().map(|e| e.value().clone()).collect();
        for game in games {
            game.on_reaction(app, reaction).await;
        }
    }

    /// 個人チャット (DM) での投票
    pub async fn on_dm(&self, app: &Arc<App>, msg: &Message) {
        let games: Vec<_> = self.games.iter().map(|e| e.value().clone()).collect();
        for game in games {
            game.on_dm(app, msg).await;
        }
    }
}

impl WordWolfGame {
    pub fn set_recruit_message(&self, id: MessageId) {
        *self.recruit_message.lock() = Some(id);
    }

    pub fn is_started(&self) -> bool {
        self.started.load(Ordering::SeqCst)
    }

    pub fn player_count(&self) -> usize {
        self.inner.lock().players.len()
    }

    async fn dm(&self, app: &App, user: UserId, text: String) {
        let result: Result<(), serenity::Error> = async {
            let channel = user.create_dm_channel(app.http()).await?;
            channel.id.say(app.http(), text).await?;
            Ok(())
        }
        .await;
        if let Err(e) = result {
            tracing::warn!("[WordWolf] DM を送れませんでした: {e}");
        }
    }

    async fn on_reaction(&self, app: &Arc<App>, reaction: &Reaction) {
        let Some(user_id) = reaction.user_id else { return };
        if reaction.member.as_ref().map(|m| m.user.bot).unwrap_or(false) || user_id == app.bot_id() {
            return;
        }
        // 募集メッセージ以外へのリアクション、開始後、参加済みのユーザーは無視する
        if *self.recruit_message.lock() != Some(reaction.message_id) {
            return;
        }
        {
            let mut inner = self.inner.lock();
            if self.is_started() || inner.players.contains(&user_id) {
                return;
            }
            inner.players.push(user_id);
        }
        self.dm(app, user_id, "ワードウルフへの参加を受け付けました。\nゲーム開始までお待ちください。\n開始コマンド: **!wordwolf start**".to_string()).await;
    }

    /// 話し合いを始める。すでに始まっていれば false
    pub async fn start(self: &Arc<Self>, app: &Arc<App>) -> bool {
        if self.is_started() {
            return false;
        }
        // 2 人以上集まるまでは開始しない
        if self.player_count() <= 1 {
            return true;
        }
        if self.started.swap(true, Ordering::SeqCst) {
            return false;
        }
        let (wolves, generals) = {
            let mut inner = self.inner.lock();
            let mut ids = inner.players.clone();
            ids.shuffle(&mut rand::rng());
            let wolf_count = self.wolfs.min(ids.len());
            let wolves: Vec<UserId> = ids.drain(..wolf_count).collect();
            inner.wolf_players = wolves.clone();
            inner.general_players = ids.clone();
            for id in inner.players.clone() {
                let name = app.cache().guild(self.guild).and_then(|g| crate::guildx::effective_name(&g, id)).unwrap_or_else(|| id.get().to_string());
                inner.names.insert(id, name);
            }
            (wolves, ids)
        };
        for id in wolves {
            self.dm(app, id, format!("ゲームが始まりました。お題: **{}**", self.theme.wolf)).await;
        }
        for id in generals {
            self.dm(app, id, format!("ゲームが始まりました。お題: **{}**", self.theme.player)).await;
        }
        let _ = self.channel.say(app.http(), "個人チャットへお題を送信しました。\nゲームを開始しました。お題に従って話し合いを始めてください。").await;
        let message = self.channel.say(app.http(), format!("残り時間: {}", format_millis((self.seconds.load(Ordering::SeqCst).max(0) as u64) * 1000))).await.ok();
        let game = self.clone();
        let app = app.clone();
        tokio::spawn(async move { game.run(app, message).await });
        true
    }

    async fn run(self: Arc<Self>, app: Arc<App>, message: Option<Message>) {
        // 1 秒ごとに残り時間を減らして、4 秒ごとに表示を更新する
        let mut tick = 0;
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;
            let remaining = self.seconds.fetch_sub(1, Ordering::SeqCst) - 1;
            tick += 1;
            if remaining < 0 {
                break;
            }
            if tick % 4 == 0 {
                if let Some(m) = &message {
                    let mut m = m.clone();
                    let text = format!("残り時間: {}", format_millis((remaining.max(0) as u64) * 1000));
                    let app = app.clone();
                    tokio::spawn(async move {
                        let _ = m.edit(app.http(), EditMessage::new().content(text)).await;
                    });
                }
            }
        }
        if let Some(m) = &message {
            let mut m = m.clone();
            let _ = m.edit(app.http(), EditMessage::new().content("残り時間: 0:00")).await;
        }
        let players = self.inner.lock().players.clone();
        let mention: String = players.iter().map(|p| format!("<@{}> ", p.get())).collect();
        let _ = self.channel.say(app.http(), format!("{mention}\n話し合いの時間が終了しました。\n個人チャットへ送信したメッセージに従ってください。")).await;
        self.vote_reception.store(true, Ordering::SeqCst);
        let mut members = String::new();
        {
            let mut inner = self.inner.lock();
            for (i, id) in players.iter().enumerate() {
                let n = (i + 1) as i32;
                let name = inner.names.get(id).cloned().unwrap_or_default();
                inner.vote_map.push((n, *id));
                members.push_str(&format!("{n}: {name}\n"));
                inner.vote_needed.push(*id);
            }
        }
        for id in &players {
            self.dm(&app, *id, format!("狼だと思う人の名前または、最初の番号を入力してください。\n```{members}```")).await;
        }
        tokio::time::sleep(Duration::from_secs(60)).await;
        if !self.ended.load(Ordering::SeqCst) && !self.inner.lock().vote_needed.is_empty() {
            let _ = self.channel.say(app.http(), "下記のプレイヤーが投票を行いませんでしたが、時間制限のためゲームを終了しました。").await;
            self.show_result(&app).await;
        }
    }

    async fn on_dm(&self, app: &Arc<App>, msg: &Message) {
        if !self.vote_reception.load(Ordering::SeqCst) || msg.author.bot {
            return;
        }
        let author = msg.author.id;
        let target = {
            let inner = self.inner.lock();
            if !inner.players.contains(&author) {
                return;
            }
            if !inner.vote_needed.contains(&author) {
                None
            } else {
                let text = msg.content.trim();
                let number: i32 = text.parse().unwrap_or(999);
                let mut found = None;
                for (id, user) in &inner.vote_map {
                    if *id == number {
                        found = Some(*user);
                    }
                    if inner.names.get(user).map(|n| n.eq_ignore_ascii_case(text)).unwrap_or(false) {
                        found = Some(*user);
                    }
                }
                Some(found)
            }
        };
        let Some(target) = target else {
            let _ = msg.channel_id.say(app.http(), "あなたは既に投票済みです！").await;
            return;
        };
        let Some(target) = target else { return };
        let (all_voted, name) = {
            let mut inner = self.inner.lock();
            *inner.voted.entry(target).or_insert(0) += 1;
            inner.vote_needed.retain(|u| *u != author);
            let total: i32 = inner.voted.values().sum();
            (total as usize == inner.players.len(), inner.names.get(&target).cloned().unwrap_or_default())
        };
        let _ = msg.channel_id.say(app.http(), format!("{name} に投票しました。")).await;
        if all_voted {
            self.show_result(app).await;
        }
    }

    pub async fn show_result(&self, app: &Arc<App>) {
        if self.ended.swap(true, Ordering::SeqCst) {
            return;
        }
        let text = {
            let mut inner = self.inner.lock();
            inner.vote_needed.clear();
            let mut msg = format!("人狼: {}\n", self.theme.wolf);
            for id in &inner.wolf_players {
                msg.push_str(&format!("{} (投票数: {})\n", inner.names.get(id).cloned().unwrap_or_default(), inner.voted.get(id).copied().unwrap_or(0)));
            }
            msg.push_str(&format!("\n市民: {}\n", self.theme.player));
            for id in &inner.general_players {
                msg.push_str(&format!("{} (投票数: {})\n", inner.names.get(id).cloned().unwrap_or_default(), inner.voted.get(id).copied().unwrap_or(0)));
            }
            msg
        };
        let _ = self.channel.say(app.http(), format!("ゲームが終了しました。結果:\n```{text}```\nもう一度始める場合は **!wordwolf** を使用してください。")).await;
        self.vote_reception.store(false, Ordering::SeqCst);
        app.game.wordwolf.remove(&self.game_id);
    }
}

#[allow(dead_code)]
fn _unused(_: &Path, _: &App) {}
