//! Akinator (https://jp.akinator.com) の Web API のクライアント。
//!
//! Kotlin 版が使っていた akiwrapper 3.0.4 (<https://github.com/markozajc/akiwrapper>) と同じ手順で通信する。
//! 最初に `/game` の HTML から session を取り出し、以降は `/answer` などの JSON で進める。

use anyhow::{anyhow, bail, Result};
use regex::Regex;
use scraper::{Html, Node, Selector};
use serde_json::Value as Json;
use std::time::Duration;

const LANGUAGE: &str = "jp";
/// 登場人物 (Theme.CHARACTER)
const THEME_ID: &str = "1";
const MAX_RETRIES: u32 = 5;

/// Akinator 側 (Cloudflare) がボットからの接続を止めているときのエラー
#[derive(Debug)]
pub struct Blocked;

impl std::fmt::Display for Blocked {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Akinator 側 (Cloudflare) のボット確認で接続が止められました")
    }
}

impl std::error::Error for Blocked {}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Answer {
    Yes,
    No,
    DontKnow,
    Probably,
    ProbablyNot,
}

impl Answer {
    fn id(self) -> i32 {
        match self {
            Answer::Yes => 0,
            Answer::No => 1,
            Answer::DontKnow => 2,
            Answer::Probably => 3,
            Answer::ProbablyNot => 4,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Question {
    pub text: String,
    pub step: i32,
    pub progression: f64,
}

#[derive(Clone, Debug)]
pub struct Guess {
    pub id: String,
    pub name: String,
    pub description: String,
    pub image: Option<String>,
    pub flag_photo: String,
    pub step: i32,
    pub progression: f64,
}

#[derive(Clone, Debug)]
pub enum Query {
    Question(Question),
    Guess(Guess),
}

pub struct AkiClient {
    http: reqwest::Client,
    session: String,
    identifier: Option<String>,
    /// Akinator 側のステップ数 (回答・取り消しのたびに増える。1 から始まる)
    server_step: i64,
    last_guess_step: i64,
    pub current: Query,
}

fn own_text(element: scraper::ElementRef<'_>) -> String {
    element
        .children()
        .filter_map(|n| match n.value() {
            Node::Text(t) => Some(t.text.to_string()),
            _ => None,
        })
        .collect::<String>()
        .trim()
        .to_string()
}

fn headers() -> reqwest::header::HeaderMap {
    use reqwest::header::{HeaderMap, HeaderValue};
    let mut h = HeaderMap::new();
    let pairs = [
        ("User-Agent", "Mozilla/5.0 (X11; Linux x86_64; rv:128.0) Gecko/20100101 Firefox/128.0"),
        ("Accept", "*/*"),
        ("Accept-Language", "en-US,en;q=0.5"),
        ("Referer", "https://en.akinator.com/game"),
        ("Content-Type", "application/x-www-form-urlencoded; charset=UTF-8"),
        ("X-Requested-With", "XMLHttpRequest"),
        ("Origin", "https://en.akinator.com"),
    ];
    for (k, v) in pairs {
        h.insert(reqwest::header::HeaderName::from_bytes(k.to_lowercase().as_bytes()).expect("header name"), HeaderValue::from_static(v));
    }
    h
}

async fn post(http: &reqwest::Client, path: &str, params: &[(&str, String)]) -> Result<String> {
    let url = format!("https://{LANGUAGE}.akinator.com{path}");
    let mut attempt = 0;
    loop {
        let response = http.post(&url).headers(headers()).form(params).timeout(Duration::from_secs(30)).send().await?;
        let status = response.status();
        if status.is_server_error() {
            if attempt < MAX_RETRIES {
                attempt += 1;
                tokio::time::sleep(Duration::from_secs(2)).await;
                continue;
            }
            bail!("HTTP {} が返り、再試行の上限 ({MAX_RETRIES} 回) を超えました", status.as_u16());
        }
        if status.is_client_error() {
            let challenged = response.headers().get("cf-mitigated").is_some_and(|v| v.as_bytes() == b"challenge");
            if challenged || (status.as_u16() == 403 && response.text().await.unwrap_or_default().contains("challenge-platform")) {
                return Err(Blocked.into());
            }
            bail!("HTTP {} が返りました", status.as_u16());
        }
        return Ok(response.text().await?);
    }
}

impl AkiClient {
    pub fn new_http() -> Result<reqwest::Client> {
        Ok(reqwest::Client::builder().connect_timeout(Duration::from_secs(15)).build()?)
    }

    /// 新しいゲームを始めて、最初の質問を取得する
    pub async fn start(http: reqwest::Client) -> Result<AkiClient> {
        let body = post(&http, "/game", &[("cm", "false".into()), ("sid", THEME_ID.into())]).await?;
        let (session, identifier, question) = {
            let doc = Html::parse_document(&body);
            // 「surprise」の表情のときは、エラー
            if let Ok(sel) = Selector::parse(".akinator-body") {
                if let Some(first) = doc.select(&sel).next().and_then(|b| b.children().find_map(scraper::ElementRef::wrap)) {
                    if first.value().attr("alt") == Some("akitude-surprise") {
                        bail!("Akinator がエラーを返しました");
                    }
                }
            }
            let session_sel = Selector::parse("#askSoundlike #session").map_err(|e| anyhow!("{e}"))?;
            let session = doc.select(&session_sel).next().and_then(|e| e.value().attr("value")).ok_or_else(|| anyhow!("応答を読み取れませんでした (session)"))?.to_string();
            let identifier = Regex::new(r"localStorage\.setItem\('identifiant', '([^']*)'\);")?.captures(&body).map(|c| c[1].to_string());
            let question_sel = Selector::parse("#question-label").map_err(|e| anyhow!("{e}"))?;
            let text = doc.select(&question_sel).next().map(own_text).ok_or_else(|| anyhow!("応答を読み取れませんでした (question)"))?;
            let step_sel = Selector::parse("#step-info").map_err(|e| anyhow!("{e}"))?;
            let step: i32 = doc.select(&step_sel).next().map(own_text).and_then(|t| t.parse().ok()).ok_or_else(|| anyhow!("応答を読み取れませんでした (step)"))?;
            (session, identifier, Question { text, step: step - 1, progression: 0.0 })
        };
        Ok(AkiClient { http, session, identifier, server_step: 1, last_guess_step: 0, current: Query::Question(question) })
    }

    fn common(&self, mut params: Vec<(&'static str, String)>) -> Vec<(&'static str, String)> {
        params.push(("cm", "false".into()));
        params.push(("sid", THEME_ID.into()));
        params.push(("session", self.session.clone()));
        params
    }

    fn parse(&mut self, body: &str, next_step: i32, previous_progression: f64) -> Result<Option<Query>> {
        let json: Json = serde_json::from_str(body).map_err(|e| anyhow!("応答を読み取れませんでした: {e}"))?;
        let completion = json["completion"].as_str().unwrap_or("OK").to_uppercase();
        if completion.starts_with("KO") {
            bail!("Akinator がエラーを返しました");
        }
        if let Some(step) = json["step"].as_i64().or_else(|| json["step"].as_str().and_then(|s| s.parse().ok())) {
            self.server_step = step;
        }
        let parsed = if completion.starts_with("SOUNDLIKE") {
            None
        } else if let Some(question) = json["question"].as_str() {
            let progression = json["progression"].as_f64().or_else(|| json["progression"].as_str().and_then(|s| s.parse().ok())).unwrap_or(0.0);
            Some(Query::Question(Question { text: question.to_string(), step: next_step, progression }))
        } else if let Some(name) = json["name_proposition"].as_str() {
            let pseudo_ignored = json["pseudo"].as_str();
            let _ = pseudo_ignored;
            self.last_guess_step = self.server_step;
            Some(Query::Guess(Guess {
                id: json["id_proposition"].to_string().trim_matches('"').to_string(),
                name: name.to_string(),
                description: json["description_proposition"].as_str().unwrap_or("").to_string(),
                image: json["photo"].as_str().map(str::to_string),
                flag_photo: json["flag_photo"].as_str().map(str::to_string).unwrap_or_else(|| json["flag_photo"].as_i64().map(|i| i.to_string()).unwrap_or_default()),
                step: next_step,
                progression: previous_progression,
            }))
        } else {
            bail!("応答を読み取れませんでした");
        };
        if let Some(q) = &parsed {
            self.current = q.clone();
        }
        Ok(parsed)
    }

    /// 質問に答える。質問が尽きて Akinator が降参したときは None
    pub async fn answer(&mut self, question: &Question, answer: Answer) -> Result<Option<Query>> {
        let params = self.common(vec![
            ("step", self.server_step.to_string()),
            ("progression", question.progression.to_string()),
            ("answer", answer.id().to_string()),
            ("step_last_proposition", self.last_guess_step.to_string()),
        ]);
        let body = post(&self.http, "/answer", &params).await?;
        self.parse(&body, question.step + 1, question.progression)
    }

    /// 1 つ前の質問に戻る
    pub async fn undo(&mut self, question: &Question) -> Result<Question> {
        if question.step == 0 {
            bail!("これ以上戻れません");
        }
        let params = self.common(vec![("step", self.server_step.to_string()), ("progression", question.progression.to_string())]);
        let body = post(&self.http, "/cancel_answer", &params).await?;
        match self.parse(&body, question.step - 1, question.progression)? {
            Some(Query::Question(q)) => Ok(q),
            _ => bail!("応答を読み取れませんでした"),
        }
    }

    /// 推測が正解だったことを Akinator に伝える (失敗しても無視する)
    pub async fn confirm(&self, guess: &Guess) {
        let Some(identifier) = &self.identifier else { return };
        let params = self.common(vec![
            ("step", self.server_step.to_string()),
            ("pid", guess.id.clone()),
            ("pflag_photo", guess.flag_photo.clone()),
            ("charac_name", guess.name.clone()),
            ("charac_desc", guess.description.clone()),
            ("identifiant", identifier.clone()),
        ]);
        if let Err(e) = post(&self.http, "/choice", &params).await {
            tracing::warn!("[Akinator] 正解の送信に失敗しました: {e:#}");
        }
    }

    /// 推測が違ったことを伝えて、続きの質問を取得する。質問が尽きたときは None
    pub async fn reject(&mut self, guess: &Guess) -> Result<Option<Query>> {
        let params = self.common(vec![("forward_answer", "1".into()), ("step", self.server_step.to_string()), ("progression", guess.progression.to_string())]);
        let body = post(&self.http, "/exclude", &params).await?;
        self.parse(&body, guess.step, guess.progression)
    }
}
