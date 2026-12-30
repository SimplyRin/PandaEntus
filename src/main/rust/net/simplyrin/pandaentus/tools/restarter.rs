//! Bot を自分で再起動する。
//!
//! 今の Bot が終了するのを待ってから起動スクリプト (start.sh / start.bat) を実行する、切り離したプロセスを用意する。
//! 終了を待つのは、終了時に保存する config.yml / data.yml を、新しい Bot が古い内容で読み込まないようにするため。
//! このあと、呼び出し側が終了する (終了処理で設定が保存される)。

use crate::utils::config::Config;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// 再起動用のスクリプトの既定の名前 (Windows は start.bat、それ以外は start.sh)
pub fn default_script() -> &'static str {
    if cfg!(windows) {
        "start.bat"
    } else {
        "start.sh"
    }
}

/// 再起動に使う起動スクリプトの名前 (config.yml の Bot.Restart-Script、なければ既定)
pub fn script_name(config: &Config) -> String {
    config.get_nonempty("Bot.Restart-Script").unwrap_or_else(|| default_script().to_string())
}

/// 再起動に使う起動スクリプト。なければ None
pub fn start_script(config: &Config) -> Option<PathBuf> {
    let path = std::path::absolute(script_name(config)).ok()?;
    path.is_file().then_some(path)
}

#[cfg(not(windows))]
fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

/// 今のプロセスが終了したあとに起動スクリプトを実行するプロセスを用意する。
/// 用意できたら true。起動スクリプトがない、または用意できなかったときは false
pub fn schedule_restart(config: &Config) -> bool {
    let Some(script) = start_script(config) else { return false };
    let folder = script.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let pid = std::process::id();

    #[cfg(windows)]
    let mut command = {
        // PowerShell の単一引用符の中では、' を '' と書く
        let dir = folder.to_string_lossy().replace('\'', "''");
        let file = script.to_string_lossy().replace('\'', "''");
        let mut c = Command::new("powershell");
        c.args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &format!("Wait-Process -Id {pid} -ErrorAction SilentlyContinue; Start-Process -FilePath '{file}' -WorkingDirectory '{dir}'")]);
        c
    };
    #[cfg(not(windows))]
    let mut command = {
        use std::os::unix::process::CommandExt;
        let dir = shell_quote(&folder.to_string_lossy());
        let file = shell_quote(&script.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
        // nohup: screen などが終了したときの SIGHUP で、このプロセスが道連れにならないようにする
        let mut c = Command::new("nohup");
        c.args(["sh", "-c", &format!("while kill -0 {pid} 2>/dev/null; do sleep 1; done; cd {dir} && exec sh {file}")]);
        // 親のプロセスグループから切り離す
        c.process_group(0);
        c
    };
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    match command.spawn() {
        Ok(_) => true,
        Err(e) => {
            tracing::warn!("[Restart] 再起動の用意に失敗しました: {e}");
            false
        }
    }
}
