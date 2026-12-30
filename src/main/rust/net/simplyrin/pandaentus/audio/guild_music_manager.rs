//! サーバーごとの音楽キューと読み上げ (TTS) の再生管理。
//!
//! - 音楽は yt-dlp で音声の URL を取得して、songbird で再生する
//! - 読み上げは音楽より優先する。読み上げている間は音楽を一時停止して、終わったら続きから再開する

use crate::app::App;
use anyhow::{anyhow, Result};
use async_trait::async_trait;
use dashmap::DashMap;
use serenity::all::{ChannelId, GuildId};
use songbird::input::metadata::YoutubeDlOutput;
use songbird::input::{AudioStream, AudioStreamError, AuxMetadata, Compose, Input, YoutubeDl};
use songbird::tracks::{PlayMode, TrackHandle};
use songbird::{Event, EventContext, EventHandler as VoiceEventHandler, TrackEvent};
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock, Weak};
use std::time::Duration;
use symphonia::core::io::MediaSource;
use uuid::Uuid;

/// 読み上げ用に生成した音声ファイルを置くフォルダ (再生が終わったら削除する)
pub const TTS_FOLDER: &str = "tts";

/// ボリュームの既定値 (Kotlin 版と同じ)
pub const DEFAULT_VOLUME: i64 = 1;

#[derive(Clone, Debug)]
pub enum Source {
    Url(String),
}

#[derive(Clone, Debug)]
pub struct TrackMeta {
    pub source: Source,
    pub title: String,
    pub author: String,
    pub duration: Option<Duration>,
    /// 再生が終わったら削除するファイル
    pub delete_after: Option<PathBuf>,
}

impl TrackMeta {
    pub fn link(&self) -> String {
        match &self.source {
            Source::Url(u) => u.clone(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TrackStatus {
    Play,
    Pause,
    End,
}

struct Playing {
    handle: TrackHandle,
    meta: TrackMeta,
}

#[derive(Default)]
pub struct GuildAudio {
    pub queue: VecDeque<TrackMeta>,
    playing: Option<Playing>,
    /// ユーザーが !pause で止めている
    pub user_paused: bool,
    /// !loop の対象 (None なら無効)
    pub loop_track: Option<TrackMeta>,
    /// !forceloop の対象 (None なら無効)
    pub force_loop: Option<TrackMeta>,
    /// 最後に !play した曲
    pub previous: Option<TrackMeta>,
    tts_queue: VecDeque<PathBuf>,
    tts_current: Option<(TrackHandle, PathBuf)>,
}

impl GuildAudio {
    /// 音楽の再生・一時停止を、今の状態に合わせる (!pause 中と読み上げ中は止める)
    fn sync_music(&self) {
        let Some(p) = &self.playing else { return };
        let _ = if self.user_paused || self.tts_current.is_some() { p.handle.pause() } else { p.handle.play() };
    }

    fn clear_music(&mut self) {
        self.queue.clear();
        if let Some(p) = self.playing.take() {
            let _ = p.handle.stop();
            if let Some(f) = &p.meta.delete_after {
                let _ = std::fs::remove_file(f);
            }
        }
        self.user_paused = false;
    }

    fn clear_tts(&mut self) {
        for f in self.tts_queue.drain(..) {
            delete_tts_file(&f);
        }
        if let Some((handle, file)) = self.tts_current.take() {
            let _ = handle.stop();
            delete_tts_file(&file);
        }
        self.sync_music();
    }

    fn reset(&mut self) {
        self.clear_music();
        self.clear_tts();
        self.loop_track = None;
        self.force_loop = None;
        self.previous = None;
    }
}

pub struct NowPlaying {
    pub meta: TrackMeta,
    pub position: Duration,
    pub paused: bool,
}

#[derive(Default)]
pub struct MusicManager {
    guilds: DashMap<GuildId, Arc<tokio::sync::Mutex<GuildAudio>>>,
}

fn intern(s: &str) -> &'static str {
    static POOL: OnceLock<parking_lot::Mutex<HashMap<String, &'static str>>> = OnceLock::new();
    let pool = POOL.get_or_init(Default::default);
    let mut pool = pool.lock();
    if let Some(v) = pool.get(s) {
        return v;
    }
    let leaked: &'static str = Box::leak(s.to_string().into_boxed_str());
    pool.insert(s.to_string(), leaked);
    leaked
}

/// yt-dlp で取得した情報を使い回して、再生を始めるときに yt-dlp をもう一度呼ばないようにする
struct ResolvedYtdl {
    ytdl: YoutubeDl<'static>,
    output: Option<YoutubeDlOutput>,
    meta: AuxMetadata,
}

#[async_trait]
impl Compose for ResolvedYtdl {
    fn create(&mut self) -> Result<AudioStream<Box<dyn MediaSource>>, AudioStreamError> {
        Err(AudioStreamError::Unsupported)
    }

    async fn create_async(&mut self) -> Result<AudioStream<Box<dyn MediaSource>>, AudioStreamError> {
        let output = match self.output.take() {
            Some(o) => o,
            None => {
                let mut results = self.ytdl.query(1).await?;
                results.swap_remove(0)
            }
        };
        self.ytdl.get_stream(&output).await
    }

    fn should_create_async(&self) -> bool {
        true
    }

    async fn aux_metadata(&mut self) -> Result<AuxMetadata, AudioStreamError> {
        Ok(self.meta.clone())
    }
}

impl MusicManager {
    pub fn state(&self, guild: GuildId) -> Arc<tokio::sync::Mutex<GuildAudio>> {
        self.guilds.entry(guild).or_default().clone()
    }

    /// URL の曲の情報を yt-dlp で取得する。そのまま再生できる Input も一緒に返す。
    pub async fn resolve_url(&self, app: &Arc<App>, url: &str) -> Result<(TrackMeta, Input)> {
        app.tools.prepare_yt_dlp().await;
        let program = app.tools.yt_dlp().ok_or_else(|| anyhow!("yt-dlp が見つかりません。"))?;
        let program = intern(&program.to_string_lossy());
        let mut ytdl = YoutubeDl::new_ytdl_like(program, app.proxy_client.clone(), url.to_string()).user_args(app.tools.yt_dlp_common_args());
        let mut results = ytdl.query(1).await.map_err(|e| anyhow!("{}", describe_stream_error(&e)))?;
        let output = results.swap_remove(0);
        let aux = output.as_aux_metadata();
        let author = output.channel.clone().or_else(|| output.uploader.clone()).or_else(|| output.artist.clone()).unwrap_or_default();
        let meta = TrackMeta {
            source: Source::Url(url.to_string()),
            title: output.title.clone().or_else(|| output.track.clone()).unwrap_or_else(|| url.to_string()),
            author,
            duration: aux.duration,
            delete_after: None,
        };
        let input = Input::Lazy(Box::new(ResolvedYtdl { ytdl, output: Some(output), meta: aux }));
        Ok((meta, input))
    }

    async fn build_input(&self, app: &Arc<App>, meta: &TrackMeta) -> Result<Input> {
        match &meta.source {
            Source::Url(url) => {
                let (_, input) = self.resolve_url(app, url).await?;
                Ok(input)
            }
        }
    }

    pub fn volume_of(app: &App, guild: GuildId) -> f32 {
        let volume = app.data.get_i64(&format!("Guild.{}.Voice-Volume", guild.get()), DEFAULT_VOLUME);
        volume.clamp(0, 150) as f32 / 100.0
    }

    /// 曲を追加する。何も再生していなければすぐに再生する。
    pub async fn play(&self, app: &Arc<App>, guild: GuildId, meta: TrackMeta, input: Option<Input>) {
        let state = self.state(guild);
        let mut st = state.lock().await;
        if st.user_paused {
            if let Some(current) = st.playing.as_ref().map(|p| p.meta.clone()) {
                st.user_paused = false;
                st.sync_music();
                drop(st);
                update_voice_status(app, guild, Some(&current), TrackStatus::Play).await;
                st = state.lock().await;
            }
        }
        if st.playing.is_some() {
            st.queue.push_back(meta);
            return;
        }
        self.start_track(app, guild, &mut st, meta, input).await;
    }

    async fn start_track(&self, app: &Arc<App>, guild: GuildId, st: &mut GuildAudio, meta: TrackMeta, input: Option<Input>) {
        let input = match input {
            Some(i) => i,
            None => match self.build_input(app, &meta).await {
                Ok(i) => i,
                Err(e) => {
                    tracing::warn!("[Music] 曲を読み込めませんでした: {} ({e:#})", meta.link());
                    if let Some(f) = &meta.delete_after {
                        let _ = std::fs::remove_file(f);
                    }
                    return;
                }
            },
        };
        let Some(call) = app.songbird.get(guild) else {
            tracing::warn!("[Music] ボイスチャンネルに接続していないため再生できません");
            if let Some(f) = &meta.delete_after {
                let _ = std::fs::remove_file(f);
            }
            return;
        };
        let handle = call.lock().await.play_input(input);
        let _ = handle.set_volume(Self::volume_of(app, guild));
        let notifier = EndNotifier { app: Arc::downgrade(app), guild, kind: Kind::Music };
        let _ = handle.add_event(Event::Track(TrackEvent::End), notifier.clone());
        let _ = handle.add_event(Event::Track(TrackEvent::Error), notifier);
        st.user_paused = false;
        st.playing = Some(Playing { handle, meta: meta.clone() });
        st.sync_music();
        let app2 = app.clone();
        tokio::spawn(async move { update_voice_status(&app2, guild, Some(&meta), TrackStatus::Play).await });
    }

    /// 次の曲へ進む。キューが空なら停止する。
    pub async fn next_track(&self, app: &Arc<App>, guild: GuildId) {
        let state = self.state(guild);
        let mut st = state.lock().await;
        self.advance(app, guild, &mut st).await;
    }

    async fn advance(&self, app: &Arc<App>, guild: GuildId, st: &mut GuildAudio) {
        if let Some(old) = st.playing.take() {
            let _ = old.handle.stop();
            if let Some(f) = &old.meta.delete_after {
                let _ = std::fs::remove_file(f);
            }
        }
        // 読み込みに失敗した曲は飛ばして、次の曲を試す
        while let Some(next) = st.queue.pop_front() {
            self.start_track(app, guild, st, next, None).await;
            if st.playing.is_some() {
                return;
            }
        }
        let app2 = app.clone();
        tokio::spawn(async move { update_voice_status(&app2, guild, None, TrackStatus::Play).await });
    }

    async fn on_music_end(&self, app: &Arc<App>, guild: GuildId, uuid: Uuid) {
        let state = self.state(guild);
        let mut st = state.lock().await;
        match &st.playing {
            Some(p) if p.handle.uuid() == uuid => {}
            _ => return,
        }
        let finished = st.playing.take().expect("playing");
        if let Some(f) = &finished.meta.delete_after {
            let _ = std::fs::remove_file(f);
        }
        if st.loop_track.is_some() {
            let has_humans = app.voice_has_humans(guild);
            let replay = if has_humans { Some(finished.meta.clone()) } else { st.force_loop.clone().map(|_| finished.meta.clone()) };
            if let Some(meta) = replay {
                tracing::info!("[Music] ループ再生: {}", meta.title);
                self.start_track(app, guild, &mut st, meta, None).await;
            } else {
                tracing::info!("[Music] 通話に Bot しかいないため、ループ再生を止めます");
            }
            return;
        }
        self.advance(app, guild, &mut st).await;
    }

    pub async fn pause(&self, app: &Arc<App>, guild: GuildId) -> bool {
        let state = self.state(guild);
        let mut st = state.lock().await;
        let Some(meta) = st.playing.as_ref().map(|p| p.meta.clone()) else { return false };
        st.user_paused = true;
        st.sync_music();
        drop(st);
        update_voice_status(app, guild, Some(&meta), TrackStatus::Pause).await;
        true
    }

    pub async fn resume(&self, app: &Arc<App>, guild: GuildId) -> bool {
        let state = self.state(guild);
        let mut st = state.lock().await;
        let Some(meta) = st.playing.as_ref().map(|p| p.meta.clone()) else { return false };
        // 読み上げ中は、読み上げが終わってから再開する
        st.user_paused = false;
        st.sync_music();
        drop(st);
        update_voice_status(app, guild, Some(&meta), TrackStatus::Play).await;
        true
    }

    /// 再生を止めて、キューも空にする
    pub async fn stop_all(&self, guild: GuildId) {
        self.state(guild).lock().await.clear_music();
    }

    /// 音楽・読み上げ・ループの状態を全て初期化する
    pub async fn reset(&self, guild: GuildId) {
        self.state(guild).lock().await.reset();
    }

    /// Bot がボイスチャンネルから切断されたあとの片付け。すでに参加し直しているときは何もしない。
    pub async fn on_disconnected(&self, app: &App, guild: GuildId) {
        let state = self.state(guild);
        let mut st = state.lock().await;
        if app.bot_voice_channel(guild).is_none() {
            st.reset();
        }
    }

    pub async fn is_force_loop(&self, guild: GuildId) -> bool {
        self.state(guild).lock().await.force_loop.is_some()
    }

    pub async fn clear_queue(&self, guild: GuildId) {
        self.state(guild).lock().await.queue.clear();
    }

    pub async fn shuffle(&self, guild: GuildId) {
        use rand::seq::SliceRandom;
        let state = self.state(guild);
        let mut st = state.lock().await;
        let mut list: Vec<TrackMeta> = st.queue.drain(..).collect();
        list.shuffle(&mut rand::rng());
        st.queue.extend(list);
    }

    pub async fn set_volume(&self, app: &App, guild: GuildId) {
        let state = self.state(guild);
        let st = state.lock().await;
        if let Some(p) = &st.playing {
            let _ = p.handle.set_volume(Self::volume_of(app, guild));
        }
    }

    pub async fn now_playing(&self, guild: GuildId) -> Option<NowPlaying> {
        let (handle, meta, user_paused) = {
            let state = self.state(guild);
            let st = state.lock().await;
            let p = st.playing.as_ref()?;
            (p.handle.clone(), p.meta.clone(), st.user_paused)
        };
        let info = handle.get_info().await.ok()?;
        let paused = user_paused || matches!(info.playing, PlayMode::Pause);
        Some(NowPlaying { meta, position: info.position, paused })
    }

    pub async fn is_playing(&self, guild: GuildId) -> bool {
        self.state(guild).lock().await.playing.is_some()
    }

    // ---- 読み上げ ----

    /// 読み上げの音声ファイル (wav) を再生待ちに入れる。再生が終わったらファイルは削除する。
    pub async fn tts_enqueue(&self, app: &Arc<App>, guild: GuildId, file: PathBuf) {
        let state = self.state(guild);
        let mut st = state.lock().await;
        if st.tts_current.is_some() {
            st.tts_queue.push_back(file);
            return;
        }
        self.tts_start(app, guild, &mut st, file).await;
    }

    async fn tts_start(&self, app: &Arc<App>, guild: GuildId, st: &mut GuildAudio, file: PathBuf) {
        let Some(call) = app.songbird.get(guild) else {
            delete_tts_file(&file);
            return;
        };
        // 音楽は songbird の別トラックとして鳴らし続けるので、読み上げの間だけ止める
        let handle = call.lock().await.play_input(songbird::input::File::new(file.clone()).into());
        let notifier = EndNotifier { app: Arc::downgrade(app), guild, kind: Kind::Tts };
        let _ = handle.add_event(Event::Track(TrackEvent::End), notifier.clone());
        let _ = handle.add_event(Event::Track(TrackEvent::Error), notifier);
        st.tts_current = Some((handle, file));
        st.sync_music();
    }

    async fn on_tts_end(&self, app: &Arc<App>, guild: GuildId, uuid: Uuid) {
        let state = self.state(guild);
        let mut st = state.lock().await;
        match &st.tts_current {
            Some((h, _)) if h.uuid() == uuid => {}
            _ => return,
        }
        let (_, file) = st.tts_current.take().expect("current");
        delete_tts_file(&file);
        if let Some(next) = st.tts_queue.pop_front() {
            self.tts_start(app, guild, &mut st, next).await;
            if st.tts_current.is_some() {
                return;
            }
        }
        st.sync_music();
    }

    /// 再生中と再生待ちの読み上げを全て破棄する
    pub async fn tts_clear(&self, guild: GuildId) {
        self.state(guild).lock().await.clear_tts();
    }

    pub async fn tts_pending(&self, guild: GuildId) -> usize {
        let state = self.state(guild);
        let st = state.lock().await;
        st.tts_queue.len() + usize::from(st.tts_current.is_some())
    }
}

/// tts フォルダの中のファイルだけ削除する
pub fn delete_tts_file(file: &Path) {
    let folder = std::fs::canonicalize(TTS_FOLDER).ok();
    let parent = file.parent().and_then(|p| std::fs::canonicalize(p).ok());
    if folder.is_some() && folder == parent {
        let _ = std::fs::remove_file(file);
    }
}

fn describe_stream_error(e: &AudioStreamError) -> String {
    let text = e.to_string();
    // yt-dlp の標準エラー出力の最後の行 (ERROR: ...) を見せる
    text.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("不明なエラー").trim().to_string()
}

#[derive(Clone, Copy)]
enum Kind {
    Music,
    Tts,
}

#[derive(Clone)]
struct EndNotifier {
    app: Weak<App>,
    guild: GuildId,
    kind: Kind,
}

#[async_trait]
impl VoiceEventHandler for EndNotifier {
    async fn act(&self, ctx: &EventContext<'_>) -> Option<Event> {
        let EventContext::Track(tracks) = ctx else { return None };
        let uuids: Vec<Uuid> = tracks.iter().map(|(_, h)| h.uuid()).collect();
        let app = self.app.upgrade()?;
        let guild = self.guild;
        let kind = self.kind;
        tokio::spawn(async move {
            for uuid in uuids {
                match kind {
                    Kind::Music => app.music.on_music_end(&app, guild, uuid).await,
                    Kind::Tts => app.music.on_tts_end(&app, guild, uuid).await,
                }
            }
        });
        None
    }
}

/// Bot が参加しているボイスチャンネルの「ステータス」(チャンネル名の下に出る一言) を更新する
pub async fn update_voice_status(app: &Arc<App>, guild: GuildId, track: Option<&TrackMeta>, status: TrackStatus) {
    let emoji = match status {
        TrackStatus::Play => ":arrow_forward:",
        TrackStatus::Pause => ":pause_button:",
        TrackStatus::End => "",
    };
    let Some(channel) = app.bot_voice_channel(guild) else { return };
    let text = match track {
        Some(t) => format!("{emoji} {}", t.title),
        None => String::new(),
    };
    if let Err(e) = set_voice_status(app, channel, &text).await {
        tracing::debug!("[Music] ボイスチャンネルのステータスを更新できませんでした: {e:#}");
    }
}

pub async fn set_voice_status(app: &App, channel: ChannelId, text: &str) -> Result<()> {
    let status: String = text.chars().take(500).collect();
    let response = app
        .http_client
        .put(format!("https://discord.com/api/v10/channels/{}/voice-status", channel.get()))
        .header("Authorization", format!("Bot {}", app.token))
        .json(&serde_json::json!({ "status": status }))
        .send()
        .await?;
    if !response.status().is_success() {
        return Err(anyhow!("HTTP {}", response.status().as_u16()));
    }
    Ok(())
}
