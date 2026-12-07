//! Open JTalk (open_jtalk コマンド) を使って、テキストから音声ファイル (wav) を生成する。
//!
//! config.yml の設定 (省略可):
//! ```yaml
//! OpenJTalk:
//!   Binary: open_jtalk
//!   Dictionary: /var/lib/mecab/dic/open-jtalk/naist-jdic
//!   VoiceDirectories:        # この中の *.htsvoice を全て声として使う (複数あれば、ユーザーごとに声の種類も変わる)
//!     - voices
//!     - /usr/share/hts-voice
//!   Charset: UTF-8           # 辞書の文字コード。Windows 用の Shift_JIS の辞書を使うときは Shift_JIS にする
//! ```
//!
//! 省略したときは、Bot のフォルダ内の open_jtalk/ (bin/open_jtalk, dic, voice)、Debian / Ubuntu、Homebrew (macOS) の順に探す。

use super::voice::TtsVoice;
use crate::config::Config;
use crate::util::executable;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::OnceLock;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

const DEFAULT_BINARY: &str = "open_jtalk";
const BINARY_CANDIDATES: [&str; 2] = ["open_jtalk/bin/open_jtalk", "open_jtalk/open_jtalk"];
const DICTIONARY_CANDIDATES: [&str; 4] = [
    "open_jtalk/dic",
    "/var/lib/mecab/dic/open-jtalk/naist-jdic",
    "/opt/homebrew/opt/open-jtalk/dic",
    "/usr/local/opt/open-jtalk/dic",
];
const DEFAULT_VOICE_DIRECTORIES: [&str; 5] =
    ["voices", "open_jtalk/voice", "/usr/share/hts-voice", "/opt/homebrew/opt/open-jtalk/voice", "/usr/local/opt/open-jtalk/voice"];
/// 音声の生成にかける時間の上限
const TIMEOUT: Duration = Duration::from_secs(15);
/// wav ファイルのヘッダの大きさ。これ以下であれば、音声が入っていない
const WAV_HEADER_SIZE: u64 = 44;

pub struct OpenJTalk {
    binary: String,
    dictionary: String,
    voice_directories: Vec<String>,
    encoding: &'static encoding_rs::Encoding,
    voices: OnceLock<Vec<PathBuf>>,
}

fn default_binary() -> String {
    BINARY_CANDIDATES
        .iter()
        .map(|c| PathBuf::from(executable(c)))
        .find(|p| p.is_file())
        .and_then(|p| std::fs::canonicalize(p).ok())
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| DEFAULT_BINARY.to_string())
}

fn default_dictionary() -> String {
    DICTIONARY_CANDIDATES.iter().find(|d| Path::new(d).is_dir()).unwrap_or(&DICTIONARY_CANDIDATES[0]).to_string()
}

fn collect_voices(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_voices(&path, out);
        } else if path.extension().map(|e| e.eq_ignore_ascii_case("htsvoice")).unwrap_or(false) {
            out.push(path);
        }
    }
}

impl OpenJTalk {
    pub fn from_config(config: &Config) -> OpenJTalk {
        let directories: Vec<String> = config.get_string_list("OpenJTalk.VoiceDirectories").into_iter().filter(|s| !s.trim().is_empty()).collect();
        // 辞書の文字コード。Windows 用に配布されている辞書は Shift_JIS のことがある
        let charset = config.get_string_or("OpenJTalk.Charset", "");
        let encoding = if charset.trim().is_empty() {
            encoding_rs::UTF_8
        } else {
            encoding_rs::Encoding::for_label(charset.trim().as_bytes()).unwrap_or_else(|| {
                tracing::warn!("[TTS] OpenJTalk.Charset ({charset}) を使用できないため、UTF-8 を使います。");
                encoding_rs::UTF_8
            })
        };
        OpenJTalk {
            binary: config.get_nonempty("OpenJTalk.Binary").unwrap_or_else(default_binary),
            dictionary: config.get_nonempty("OpenJTalk.Dictionary").unwrap_or_else(default_dictionary),
            voice_directories: if directories.is_empty() { DEFAULT_VOICE_DIRECTORIES.iter().map(|s| s.to_string()).collect() } else { directories },
            encoding,
            voices: OnceLock::new(),
        }
    }

    /// 使える声 (音声モデル) の一覧。名前順に並べるので、構成が同じなら再起動しても同じ順番になる。
    /// 起動後に追加した声を使うには、再起動が必要。
    pub fn voices(&self) -> &[PathBuf] {
        self.voices.get_or_init(|| {
            let mut all = Vec::new();
            for dir in &self.voice_directories {
                let dir = Path::new(dir);
                if dir.is_dir() {
                    collect_voices(dir, &mut all);
                }
            }
            all.sort_by_key(|p| p.file_name().map(|n| n.to_os_string()));
            all.dedup_by_key(|p| p.file_name().map(|n| n.to_os_string()));
            all
        })
    }

    /// Open JTalk を実行できる状態かどうか (コマンド、辞書、音声モデルが揃っているか)
    pub async fn is_ready(&self) -> bool {
        if !Path::new(&self.dictionary).is_dir() || self.voices().is_empty() {
            return false;
        }
        // 引数なしで実行すると、使い方を表示してすぐに終了する
        let child = Command::new(&self.binary).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).kill_on_drop(true).spawn();
        match child {
            Ok(mut child) => {
                if tokio::time::timeout(Duration::from_secs(5), child.wait()).await.is_err() {
                    let _ = child.kill().await;
                }
                true
            }
            Err(_) => false,
        }
    }

    /// text を読み上げた音声を output (wav) に生成する。成功したら true
    pub async fn synthesize(&self, text: &str, voice: &TtsVoice, output: &Path) -> bool {
        let child = Command::new(&self.binary)
            .arg("-x")
            .arg(&self.dictionary)
            .arg("-m")
            .arg(std::fs::canonicalize(&voice.file).unwrap_or_else(|_| voice.file.clone()))
            .arg("-fm")
            .arg(format!("{:.2}", voice.pitch))
            .arg("-r")
            .arg(format!("{:.2}", voice.rate))
            .arg("-ow")
            .arg(output)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn();
        let mut child = match child {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!("[TTS] open_jtalk を起動できませんでした: {e}");
                return false;
            }
        };
        // テキストは標準入力で渡す (コマンドラインに含めないので、記号などがオプションとして解釈されない)
        if let Some(mut stdin) = child.stdin.take() {
            let line = format!("{text}\n");
            let (bytes, _, _) = self.encoding.encode(&line);
            let _ = stdin.write_all(&bytes).await;
        }
        match tokio::time::timeout(TIMEOUT, child.wait()).await {
            Ok(Ok(status)) => status.success() && std::fs::metadata(output).map(|m| m.len() > WAV_HEADER_SIZE).unwrap_or(false),
            Ok(Err(_)) => false,
            Err(_) => {
                let _ = child.kill().await;
                false
            }
        }
    }
}
