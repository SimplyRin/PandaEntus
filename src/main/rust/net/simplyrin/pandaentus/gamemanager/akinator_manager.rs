//! アキネーター。
//!
//! - `!akinator`: チャンネル全体でプレイ (1 チャンネルにつき 1 ゲーム)
//! - `/akinator`: 開始ユーザーだけに見えるメッセージで、全体プレイにするか自分だけで遊ぶかを聞く。
//!   自分だけで遊んだ場合は、最後に結果をチャンネルへ共有するか聞く (1 ユーザーにつき 1 ゲーム)

use crate::gamemanager::akinator_client as client;
use client::{AkiClient, Answer, Query};
use crate::app::App;
use crate::utils::util::short_id;
use dashmap::DashMap;
use parking_lot::Mutex;
use serenity::all::*;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const BUTTON_PREFIX: &str = "aki:";
const MODE_PREFIX: &str = "aki:mode:";
const MODE_PUBLIC: &str = "public";
const MODE_PRIVATE: &str = "private";
/// 個人プレイの ephemeral メッセージは、インタラクションのトークン (15 分で失効) でしか編集できないため、それより短くする
const IDLE_TIMEOUT: Duration = Duration::from_secs(10 * 60);
const CONNECTING_MESSAGE: &str = "アキネーターに接続しています...。\nボタン、または番号 (1〜5) を発言して回答してください。一つ戻る場合は \"もどる\" (7)、中止する場合は \"やめる\" (8)。";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Yes,
    No,
    DontKnow,
    Probably,
    ProbablyNot,
    Back,
    Quit,
    Share,
    NoShare,
}

impl Action {
    fn code(self) -> &'static str {
        match self {
            Action::Yes => "y",
            Action::No => "n",
            Action::DontKnow => "d",
            Action::Probably => "p",
            Action::ProbablyNot => "pn",
            Action::Back => "back",
            Action::Quit => "quit",
            Action::Share => "share",
            Action::NoShare => "noshare",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Action::Yes => "はい",
            Action::No => "いいえ",
            Action::DontKnow => "わからない",
            Action::Probably => "たぶんそう",
            Action::ProbablyNot => "たぶん違う",
            Action::Back => "もどる",
            Action::Quit => "やめる",
            Action::Share => "チャンネルに共有する",
            Action::NoShare => "共有しない",
        }
    }

    fn from_code(code: &str) -> Option<Action> {
        [Action::Yes, Action::No, Action::DontKnow, Action::Probably, Action::ProbablyNot, Action::Back, Action::Quit, Action::Share, Action::NoShare].into_iter().find(|a| a.code() == code)
    }

    fn answer(self) -> Option<Answer> {
        match self {
            Action::Yes => Some(Answer::Yes),
            Action::No => Some(Answer::No),
            Action::DontKnow => Some(Answer::DontKnow),
            Action::Probably => Some(Answer::Probably),
            Action::ProbablyNot => Some(Answer::ProbablyNot),
            _ => None,
        }
    }

    /// 全体プレイでのチャットによる回答
    fn from_text(text: &str) -> Option<Action> {
        match text.trim().to_lowercase().as_str() {
            "はい" | "1" | "１" => Some(Action::Yes),
            "いいえ" | "2" | "２" => Some(Action::No),
            "わからない" | "分からない" | "3" | "３" => Some(Action::DontKnow),
            "たぶんそう" | "部分的にそう" | "4" | "４" => Some(Action::Probably),
            "たぶん違う" | "たぶんちがう" | "そうでもない" | "5" | "５" => Some(Action::ProbablyNot),
            "もどる" | "戻る" | "7" | "７" => Some(Action::Back),
            "やめる" | "8" | "８" => Some(Action::Quit),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum State {
    Connecting,
    Playing,
    AwaitingShare,
    Ended,
}

struct GameResult {
    won: bool,
    name: Option<String>,
    description: Option<String>,
    image_url: Option<String>,
    question_count: i32,
}

#[derive(Default)]
struct Inner {
    client: Option<AkiClient>,
    /// 全体プレイ: 回答待ちの質問メッセージ
    current_message: Option<(MessageId, CreateEmbed)>,
    /// 個人プレイ: ephemeral メッセージを編集するためのトークン (15 分で失効する)
    hook_token: Option<String>,
    result: Option<GameResult>,
}

pub struct AkinatorSession {
    pub id: String,
    pub channel: ChannelId,
    pub owner: UserId,
    owner_name: String,
    owner_avatar: String,
    pub is_public: bool,
    state: Mutex<State>,
    last_activity: Mutex<Instant>,
    /// 処理中の入力があるか。true の間は他の入力を受け付けない
    busy: AtomicBool,
    /// 表示中の質問の番号。古いメッセージのボタンが押された場合の判定に使う
    turn: AtomicU32,
    inner: tokio::sync::Mutex<Inner>,
    http: Mutex<Option<reqwest::Client>>,
}

#[derive(Default)]
pub struct AkinatorManager {
    sessions: DashMap<String, Arc<AkinatorSession>>,
    public_sessions: DashMap<ChannelId, String>,
    private_sessions: DashMap<UserId, String>,
    pending_mode: DashMap<String, Instant>,
}

fn describe(e: &anyhow::Error) -> String {
    format!("{e}")
}

impl AkinatorManager {
    /// `!akinator`: チャンネル全体で開始する
    pub async fn start_public(&self, app: &Arc<App>, channel: ChannelId, owner: &User, owner_name: String) {
        let Some(session) = self.create_public_session(channel, owner, owner_name) else {
            let _ = channel.say(app.http(), "このチャンネルではすでにアキネーターが進行中です。").await;
            return;
        };
        let _ = channel.say(app.http(), CONNECTING_MESSAGE).await;
        let app = app.clone();
        tokio::spawn(async move { session.start(&app, None).await });
    }

    /// `/akinator`: 開始ユーザーだけに見えるメッセージで、遊び方を選んでもらう
    pub async fn prompt_mode(&self, app: &Arc<App>, interaction: &CommandInteraction) {
        let token = short_id();
        self.pending_mode.insert(token.clone(), Instant::now());
        let content = "**アキネーターを始めます。どちらで遊びますか？**\n・**自分だけで遊ぶ**: あなただけに見えるメッセージで進行します。最後に結果をチャンネルへ共有するか選べます\n・**チャンネル全体で遊ぶ**: `!akinator` と同じく、このチャンネルの全員で回答します";
        let message = CreateInteractionResponseMessage::new().content(content).ephemeral(true).components(vec![CreateActionRow::Buttons(vec![
            CreateButton::new(format!("{MODE_PREFIX}{token}:{MODE_PRIVATE}")).label("自分だけで遊ぶ").style(ButtonStyle::Primary),
            CreateButton::new(format!("{MODE_PREFIX}{token}:{MODE_PUBLIC}")).label("チャンネル全体で遊ぶ").style(ButtonStyle::Secondary),
        ])]);
        if let Err(e) = interaction.create_response(app.http(), CreateInteractionResponse::Message(message)).await {
            tracing::warn!("[Akinator] {e}");
        }
    }

    /// ボタンが押されたとき
    pub async fn on_component(&self, app: &Arc<App>, interaction: &ComponentInteraction) {
        let custom_id = interaction.data.custom_id.as_str();
        if !custom_id.starts_with(BUTTON_PREFIX) {
            return;
        }
        if let Some(rest) = custom_id.strip_prefix(MODE_PREFIX) {
            self.on_mode_chosen(app, interaction, rest).await;
            return;
        }
        // aki:<セッション ID>:<質問番号>:<アクション>
        let parts: Vec<&str> = custom_id.trim_start_matches(BUTTON_PREFIX).split(':').collect();
        let session = parts.first().and_then(|id| self.sessions.get(*id).map(|s| s.clone()));
        let turn = parts.get(1).and_then(|t| t.parse::<u32>().ok());
        let action = parts.get(2).and_then(|a| Action::from_code(a));
        let (Some(session), Some(turn), Some(action)) = (session, turn, action) else {
            ephemeral_reply(app, interaction, "このアキネーターはすでに終了しています。").await;
            return;
        };
        session.on_button(app, interaction, turn, action).await;
    }

    /// 全体プレイのチャンネルでの発言
    pub async fn on_message(&self, app: &Arc<App>, msg: &Message) {
        if msg.author.bot {
            return;
        }
        let Some(session_id) = self.public_sessions.get(&msg.channel_id).map(|s| s.clone()) else { return };
        let Some(session) = self.sessions.get(&session_id).map(|s| s.clone()) else { return };
        session.on_text(app, &msg.author, &msg.content).await;
    }

    async fn on_mode_chosen(&self, app: &Arc<App>, interaction: &ComponentInteraction, value: &str) {
        let token = value.split(':').next().unwrap_or("");
        let mode = value.split(':').nth(1).unwrap_or("");
        if self.pending_mode.remove(token).is_none() {
            ephemeral_reply(app, interaction, "この選択はすでに終了しています。もう一度 `/akinator` を実行してください。").await;
            return;
        }
        let channel = interaction.channel_id;
        let user = &interaction.user;
        let user_name = interaction.member.as_ref().map(|m| m.display_name().to_string()).unwrap_or_else(|| user.display_name().to_string());
        match mode {
            MODE_PUBLIC => {
                let Some(session) = self.create_public_session(channel, user, user_name.clone()) else {
                    update_message(app, interaction, "このチャンネルではすでにアキネーターが進行中です。").await;
                    return;
                };
                update_message(app, interaction, "チャンネル全体でアキネーターを開始しました。").await;
                let _ = channel.say(app.http(), format!("**{user_name} さんがアキネーターを開始しました！**\n{CONNECTING_MESSAGE}")).await;
                let app = app.clone();
                tokio::spawn(async move { session.start(&app, None).await });
            }
            MODE_PRIVATE => {
                let session = Arc::new(AkinatorSession::new(channel, user, user_name, false));
                // 同じユーザーの古い個人プレイは終了させる
                if let Some(old_id) = self.private_sessions.insert(user.id, session.id.clone()) {
                    if let Some(old) = self.sessions.get(&old_id).map(|s| s.clone()) {
                        old.terminate(app, "新しいアキネーターを開始したため、このゲームは終了しました。").await;
                    }
                }
                self.sessions.insert(session.id.clone(), session.clone());
                update_message(app, interaction, "**アキネーターに接続しています...。**").await;
                let token = interaction.token.clone();
                let app = app.clone();
                tokio::spawn(async move { session.start(&app, Some(token)).await });
            }
            _ => ephemeral_reply(app, interaction, "不明な選択です。").await,
        }
    }

    /// すでにそのチャンネルで全体プレイが進行中の場合は None
    fn create_public_session(&self, channel: ChannelId, owner: &User, owner_name: String) -> Option<Arc<AkinatorSession>> {
        let session = Arc::new(AkinatorSession::new(channel, owner, owner_name, true));
        if self.public_sessions.contains_key(&channel) {
            return None;
        }
        self.public_sessions.insert(channel, session.id.clone());
        self.sessions.insert(session.id.clone(), session.clone());
        Some(session)
    }

    pub fn remove(&self, session: &AkinatorSession) {
        self.sessions.remove(&session.id);
        if session.is_public {
            self.public_sessions.remove_if(&session.channel, |_, id| *id == session.id);
        } else {
            self.private_sessions.remove_if(&session.owner, |_, id| *id == session.id);
        }
    }

    /// 1 分ごとに呼ぶ。一定時間操作がないゲームを終了する
    pub async fn expire_idle(&self, app: &Arc<App>) {
        let sessions: Vec<_> = self.sessions.iter().map(|e| e.value().clone()).collect();
        for session in sessions {
            if *session.state.lock() == State::Connecting {
                continue;
            }
            if session.last_activity.lock().elapsed() >= IDLE_TIMEOUT {
                session.terminate(app, "⌛ 一定時間操作がなかったため、アキネーターを終了しました。").await;
            }
        }
        self.pending_mode.retain(|_, created| created.elapsed() < IDLE_TIMEOUT);
    }
}

async fn ephemeral_reply(app: &Arc<App>, interaction: &ComponentInteraction, text: &str) {
    let message = CreateInteractionResponseMessage::new().content(text).ephemeral(true);
    if let Err(e) = interaction.create_response(app.http(), CreateInteractionResponse::Message(message)).await {
        tracing::warn!("[Akinator] {e}");
    }
}

/// ボタンのメッセージの内容を置き換えて、ボタンを消す
async fn update_message(app: &Arc<App>, interaction: &ComponentInteraction, text: &str) {
    let message = CreateInteractionResponseMessage::new().content(text).components(vec![]);
    if let Err(e) = interaction.create_response(app.http(), CreateInteractionResponse::UpdateMessage(message)).await {
        tracing::warn!("[Akinator] {e}");
    }
}

impl AkinatorSession {
    fn new(channel: ChannelId, owner: &User, owner_name: String, is_public: bool) -> AkinatorSession {
        AkinatorSession {
            id: short_id(),
            channel,
            owner: owner.id,
            owner_name,
            owner_avatar: owner.face(),
            is_public,
            state: Mutex::new(State::Connecting),
            last_activity: Mutex::new(Instant::now()),
            busy: AtomicBool::new(false),
            turn: AtomicU32::new(0),
            inner: tokio::sync::Mutex::new(Inner::default()),
            http: Mutex::new(None),
        }
    }

    fn touch(&self) {
        *self.last_activity.lock() = Instant::now();
    }

    fn is_ended(&self) -> bool {
        *self.state.lock() == State::Ended
    }

    fn button_id(&self, turn: u32, action: Action) -> String {
        format!("{BUTTON_PREFIX}{}:{turn}:{}", self.id, action.code())
    }

    /// 全体プレイでは発言で回答する際の番号もボタンに表示する
    fn label(&self, number: u32, text: &str) -> String {
        if self.is_public {
            format!("{number}. {text}")
        } else {
            text.to_string()
        }
    }

    fn end(&self, app: &App) {
        *self.state.lock() = State::Ended;
        app.game.akinator.remove(self);
    }

    /// Akinator に接続して最初の質問を表示する
    pub async fn start(self: &Arc<Self>, app: &Arc<App>, hook_token: Option<String>) {
        if self.busy.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
            return;
        }
        let result: anyhow::Result<()> = async {
            self.inner.lock().await.hook_token = hook_token;
            // ロックは 1 回だけ取る。match の条件の中で lock() すると、ロックが match の終わりまで外れず、
            // None の枝で同じロックを取り直したときにデッドロックして Bot 全体が止まる (1 コアの VPS では処理スレッドが 1 本しかない)
            let http = {
                let mut slot = self.http.lock();
                match slot.as_ref() {
                    Some(h) => h.clone(),
                    None => {
                        let h = AkiClient::new_http()?;
                        *slot = Some(h.clone());
                        h
                    }
                }
            };
            let client = AkiClient::start(http).await?;
            let first = client.current.clone();
            self.inner.lock().await.client = Some(client);
            *self.state.lock() = State::Playing;
            self.touch();
            self.show_query(app, &first).await;
            Ok(())
        }
        .await;
        if let Err(e) = result {
            tracing::warn!("[Akinator] 接続できませんでした: {e:#}");
            let message = if e.downcast_ref::<client::Blocked>().is_some() {
                "**アキネーターに接続できませんでした。**\nアキネーター側がボットからの接続を止めているため、今は使えません。".to_string()
            } else {
                format!("**アキネーターに接続できませんでした。**\n時間をおいてもう一度お試しください。\n-# {}", describe(&e))
            };
            self.end(app);
            if self.is_public {
                let _ = self.channel.say(app.http(), message).await;
            } else {
                self.edit_private(app, EditInteractionResponse::new().content(message).embeds(vec![]).components(vec![])).await;
            }
        }
        self.busy.store(false, Ordering::SeqCst);
    }

    async fn on_button(self: &Arc<Self>, app: &Arc<App>, interaction: &ComponentInteraction, turn: u32, action: Action) {
        if self.is_ended() {
            ephemeral_reply(app, interaction, "このアキネーターはすでに終了しています。").await;
            return;
        }
        if turn != self.turn.load(Ordering::SeqCst) {
            ephemeral_reply(app, interaction, "この質問にはすでに回答済みです。").await;
            return;
        }
        if self.busy.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
            ephemeral_reply(app, interaction, "処理中です。少し待ってからもう一度押してください。").await;
            return;
        }
        let _ = interaction.create_response(app.http(), CreateInteractionResponse::Acknowledge).await;
        if !self.is_public {
            self.inner.lock().await.hook_token = Some(interaction.token.clone());
        }
        let session = self.clone();
        let app = app.clone();
        let interaction = interaction.clone();
        tokio::spawn(async move {
            let notify_app = app.clone();
            let notify_interaction = interaction.clone();
            let result = session
                .process(&app, action, interaction.user.id, interaction.user.display_name(), move |notice| {
                    let app = notify_app.clone();
                    let interaction = notify_interaction.clone();
                    async move {
                        let _ = interaction.create_followup(app.http(), CreateInteractionResponseFollowup::new().content(notice).ephemeral(true)).await;
                    }
                })
                .await;
            if let Err(e) = result {
                tracing::warn!("[Akinator] {e:#}");
                let _ = interaction
                    .create_followup(app.http(), CreateInteractionResponseFollowup::new().content(format!("アキネーターとの通信に失敗しました。もう一度お試しください。\n-# {}", describe(&e))).ephemeral(true))
                    .await;
            }
            session.busy.store(false, Ordering::SeqCst);
        });
    }

    /// 全体プレイで回答らしい発言があったとき
    async fn on_text(self: &Arc<Self>, app: &Arc<App>, user: &User, text: &str) {
        if !self.is_public || *self.state.lock() != State::Playing {
            return;
        }
        let Some(action) = Action::from_text(text) else { return };
        if self.busy.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
            return;
        }
        let session = self.clone();
        let app = app.clone();
        let user_id = user.id;
        let user_name = user.display_name().to_string();
        tokio::spawn(async move {
            let channel = session.channel;
            let notify_app = app.clone();
            let result = session
                .process(&app, action, user_id, &user_name, move |notice| {
                    let app = notify_app.clone();
                    async move {
                        let _ = channel.say(app.http(), notice).await;
                    }
                })
                .await;
            if let Err(e) = result {
                tracing::warn!("[Akinator] {e:#}");
                let _ = session.channel.say(app.http(), format!("アキネーターとの通信に失敗しました。もう一度回答してください。\n-# {}", describe(&e))).await;
            }
            session.busy.store(false, Ordering::SeqCst);
        });
    }

    /// 一定時間操作がなかった場合などにゲームを終了する。処理中の場合は何もしない
    pub async fn terminate(self: &Arc<Self>, app: &Arc<App>, reason: &str) -> bool {
        if self.busy.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
            return false;
        }
        if !self.is_ended() {
            self.end(app);
            if self.is_public {
                self.strip_current_message(app, None).await;
                let _ = self.channel.say(app.http(), reason).await;
            } else {
                let has_result = self.inner.lock().await.result.is_some();
                let mut edit = EditInteractionResponse::new().content(reason).components(vec![]);
                if !has_result {
                    edit = edit.embeds(vec![]);
                }
                self.edit_private(app, edit).await;
            }
        }
        self.busy.store(false, Ordering::SeqCst);
        true
    }

    async fn process<F, Fut>(self: &Arc<Self>, app: &Arc<App>, action: Action, actor: UserId, actor_name: &str, notify: F) -> anyhow::Result<()>
    where
        F: Fn(String) -> Fut,
        Fut: std::future::Future<Output = ()>,
    {
        self.touch();
        let state = *self.state.lock();
        match state {
            State::Playing => self.process_play(app, action, actor, actor_name, notify).await,
            State::AwaitingShare => self.process_share(app, action).await,
            _ => Ok(()),
        }
    }

    async fn process_play<F, Fut>(self: &Arc<Self>, app: &Arc<App>, action: Action, _actor: UserId, actor_name: &str, notify: F) -> anyhow::Result<()>
    where
        F: Fn(String) -> Fut,
        Fut: std::future::Future<Output = ()>,
    {
        let current = {
            let inner = self.inner.lock().await;
            inner.client.as_ref().map(|c| c.current.clone())
        };
        let Some(current) = current else { return Ok(()) };
        if action == Action::Quit {
            self.quit(app, actor_name).await;
            return Ok(());
        }
        match current {
            Query::Question(question) => {
                if action == Action::Back {
                    if question.step == 0 {
                        notify("これ以上戻れません。".to_string()).await;
                        return Ok(());
                    }
                    let previous = {
                        let mut inner = self.inner.lock().await;
                        inner.client.as_mut().expect("client").undo(&question).await?
                    };
                    self.advance(app, Query::Question(previous), actor_name, action.label()).await;
                    return Ok(());
                }
                let Some(answer) = action.answer() else { return Ok(()) };
                let next = {
                    let mut inner = self.inner.lock().await;
                    inner.client.as_mut().expect("client").answer(&question, answer).await?
                };
                match next {
                    // 候補が尽きて Akinator が降参した
                    None => self.finish(app, GameResult { won: false, name: None, description: None, image_url: None, question_count: question.step + 1 }, actor_name, action.label()).await,
                    Some(next) => self.advance(app, next, actor_name, action.label()).await,
                }
            }
            Query::Guess(guess) => match action {
                Action::Yes => {
                    {
                        let inner = self.inner.lock().await;
                        inner.client.as_ref().expect("client").confirm(&guess).await;
                    }
                    let description = Some(guess.description.clone()).filter(|d| !d.trim().is_empty() && d != "---");
                    let result = GameResult { won: true, name: Some(guess.name.clone()), description, image_url: guess.image.clone(), question_count: guess.step + 1 };
                    self.finish(app, result, actor_name, "正解！").await;
                }
                Action::No => {
                    let next = {
                        let mut inner = self.inner.lock().await;
                        inner.client.as_mut().expect("client").reject(&guess).await?
                    };
                    match next {
                        None => self.finish(app, GameResult { won: false, name: None, description: None, image_url: None, question_count: guess.step + 1 }, actor_name, "違う").await,
                        Some(next) => self.advance(app, next, actor_name, "違う").await,
                    }
                }
                _ => {}
            },
        }
        Ok(())
    }

    async fn process_share(self: &Arc<Self>, app: &Arc<App>, action: Action) -> anyhow::Result<()> {
        match action {
            Action::Share => {
                let embed = {
                    let inner = self.inner.lock().await;
                    inner.result.as_ref().map(|r| self.result_embed(r, true))
                };
                let Some(embed) = embed else { return Ok(()) };
                let shared = self.channel.send_message(app.http(), CreateMessage::new().embed(embed)).await.is_ok();
                self.end(app);
                let content = if shared { "チャンネルに結果を共有しました！" } else { "チャンネルへの投稿に失敗したため、共有できませんでした。" };
                self.edit_private(app, EditInteractionResponse::new().content(content).components(vec![])).await;
            }
            Action::NoShare => {
                self.end(app);
                self.edit_private(app, EditInteractionResponse::new().content("結果は共有しませんでした。").components(vec![])).await;
            }
            _ => {}
        }
        Ok(())
    }

    async fn advance(self: &Arc<Self>, app: &Arc<App>, next: Query, actor_name: &str, label: &str) {
        self.strip_current_message(app, Some(format!("→ {label} ({actor_name})"))).await;
        self.show_query(app, &next).await;
    }

    async fn quit(self: &Arc<Self>, app: &Arc<App>, actor_name: &str) {
        self.end(app);
        if self.is_public {
            self.strip_current_message(app, Some(format!("→ やめる ({actor_name})"))).await;
            let _ = self.channel.say(app.http(), ":pray: アキネーターを終了しました。").await;
        } else {
            self.edit_private(app, EditInteractionResponse::new().content(":pray: アキネーターを終了しました。").embeds(vec![]).components(vec![])).await;
        }
    }

    async fn finish(self: &Arc<Self>, app: &Arc<App>, result: GameResult, actor_name: &str, label: &str) {
        let embed = self.result_embed(&result, false);
        self.inner.lock().await.result = Some(result);
        if self.is_public {
            self.end(app);
            self.strip_current_message(app, Some(format!("→ {label} ({actor_name})"))).await;
            let _ = self.channel.send_message(app.http(), CreateMessage::new().embed(embed)).await;
            return;
        }
        // 個人プレイは結果を見せてから、チャンネルに共有するか聞く
        *self.state.lock() = State::AwaitingShare;
        let turn = self.turn.fetch_add(1, Ordering::SeqCst) + 1;
        self.edit_private(
            app,
            EditInteractionResponse::new().content("この結果をチャンネルに共有しますか？").embeds(vec![embed]).components(vec![CreateActionRow::Buttons(vec![
                CreateButton::new(self.button_id(turn, Action::Share)).label(Action::Share.label()).style(ButtonStyle::Primary),
                CreateButton::new(self.button_id(turn, Action::NoShare)).label(Action::NoShare.label()).style(ButtonStyle::Secondary),
            ])]),
        )
        .await;
    }

    async fn show_query(self: &Arc<Self>, app: &Arc<App>, query: &Query) {
        let turn = self.turn.fetch_add(1, Ordering::SeqCst) + 1;
        let (embed, rows) = match query {
            Query::Question(q) => {
                let mut embed = CreateEmbed::new().author(CreateEmbedAuthor::new(format!("進行度: {:.0}% ({} 問目)", q.progression, q.step + 1))).description(format!("**{}**", q.text));
                if self.is_public {
                    embed = embed.footer(CreateEmbedFooter::new("ボタン、または番号を発言して回答できます"));
                }
                let rows = vec![
                    CreateActionRow::Buttons(vec![
                        CreateButton::new(self.button_id(turn, Action::Yes)).label(self.label(1, Action::Yes.label())).style(ButtonStyle::Success),
                        CreateButton::new(self.button_id(turn, Action::No)).label(self.label(2, Action::No.label())).style(ButtonStyle::Danger),
                        CreateButton::new(self.button_id(turn, Action::DontKnow)).label(self.label(3, Action::DontKnow.label())).style(ButtonStyle::Secondary),
                        CreateButton::new(self.button_id(turn, Action::Probably)).label(self.label(4, Action::Probably.label())).style(ButtonStyle::Primary),
                        CreateButton::new(self.button_id(turn, Action::ProbablyNot)).label(self.label(5, Action::ProbablyNot.label())).style(ButtonStyle::Primary),
                    ]),
                    CreateActionRow::Buttons(vec![
                        CreateButton::new(self.button_id(turn, Action::Back)).label(self.label(7, Action::Back.label())).style(ButtonStyle::Secondary).disabled(q.step == 0),
                        CreateButton::new(self.button_id(turn, Action::Quit)).label(self.label(8, Action::Quit.label())).style(ButtonStyle::Danger),
                    ]),
                ];
                (embed, rows)
            }
            Query::Guess(g) => {
                let mut embed = CreateEmbed::new().author(CreateEmbedAuthor::new("あなたが想像しているのは...")).title(&g.name);
                if !g.description.trim().is_empty() && g.description != "---" {
                    embed = embed.description(&g.description);
                }
                if let Some(image) = &g.image {
                    embed = embed.image(image);
                }
                let rows = vec![CreateActionRow::Buttons(vec![
                    CreateButton::new(self.button_id(turn, Action::Yes)).label(self.label(1, "正解！")).style(ButtonStyle::Success),
                    CreateButton::new(self.button_id(turn, Action::No)).label(self.label(2, "違うので続ける")).style(ButtonStyle::Secondary),
                    CreateButton::new(self.button_id(turn, Action::Quit)).label(self.label(8, Action::Quit.label())).style(ButtonStyle::Danger),
                ])];
                (embed, rows)
            }
        };
        if self.is_public {
            match self.channel.send_message(app.http(), CreateMessage::new().embed(embed.clone()).components(rows)).await {
                Ok(message) => self.inner.lock().await.current_message = Some((message.id, embed)),
                Err(e) => tracing::warn!("[Akinator] {e}"),
            }
        } else {
            self.edit_private(app, EditInteractionResponse::new().content("").embeds(vec![embed]).components(rows)).await;
        }
    }

    fn result_embed(&self, result: &GameResult, for_share: bool) -> CreateEmbed {
        let mut embed = CreateEmbed::new();
        if for_share {
            embed = embed.author(CreateEmbedAuthor::new(format!("{} さんのアキネーター結果", self.owner_name)).icon_url(&self.owner_avatar));
        }
        if result.won {
            let name = result.name.clone().unwrap_or_else(|| "?".into());
            let description = format!("**{}**{}", name, result.description.as_ref().map(|d| format!("\n{d}")).unwrap_or_default());
            embed = embed.title("🎉 アキネーターが当てました！").description(description).footer(CreateEmbedFooter::new(format!("{} 問目で正解", result.question_count)));
            if let Some(image) = &result.image_url {
                embed = embed.image(image);
            }
            embed
        } else {
            embed.title("😵 アキネーターの負けです...").description("思い浮かべていたものを当てられませんでした。").footer(CreateEmbedFooter::new(format!("{} 問で降参", result.question_count)))
        }
    }

    /// 全体プレイ: 回答済みの質問メッセージからボタンを外し、誰が何と答えたかを残す
    async fn strip_current_message(&self, app: &Arc<App>, footer: Option<String>) {
        let current = self.inner.lock().await.current_message.take();
        let Some((message_id, embed)) = current else { return };
        let mut edit = EditMessage::new().components(vec![]);
        if let Some(footer) = footer {
            edit = edit.embed(embed.footer(CreateEmbedFooter::new(footer)));
        }
        if let Err(e) = self.channel.edit_message(app.http(), message_id, edit).await {
            tracing::warn!("[Akinator] {e}");
        }
    }

    async fn edit_private(&self, app: &Arc<App>, edit: EditInteractionResponse) {
        let token = self.inner.lock().await.hook_token.clone();
        let Some(token) = token else { return };
        if let Err(e) = edit.execute(app.http(), &token).await {
            tracing::warn!("[Akinator] {e}");
        }
    }
}
