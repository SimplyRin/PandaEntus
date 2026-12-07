//! ビルド日時・Git のコミット・主要ライブラリのバージョンをビルドに埋め込む。

use std::process::Command;

fn lock_version(lock: &str, name: &str) -> String {
    let mut lines = lock.lines();
    while let Some(line) = lines.next() {
        if line.trim() == format!("name = \"{name}\"") {
            if let Some(v) = lines.next() {
                return v.trim().trim_start_matches("version = ").trim_matches('"').to_string();
            }
        }
    }
    "unknown".to_string()
}

fn main() {
    let now = Command::new("date").args(["+%Y-%m-%d %H:%M:%S"]).output().ok().and_then(|o| String::from_utf8(o.stdout).ok()).unwrap_or_default();
    println!("cargo:rustc-env=BUILD_TIME={}", now.trim());

    // GitHub Actions でビルドしたときは SHA / 実行番号が環境変数で渡される
    let sha = std::env::var("SHA").ok().filter(|s| !s.is_empty()).or_else(|| {
        Command::new("git").args(["rev-parse", "--short", "HEAD"]).output().ok().filter(|o| o.status.success()).and_then(|o| String::from_utf8(o.stdout).ok()).map(|s| s.trim().to_string())
    });
    println!("cargo:rustc-env=GIT_SHA={}", sha.unwrap_or_default());

    // GitHub Actions でビルドしたときだけ、ビルド番号 (リリースのタグの v123 の 123) が環境変数で渡される
    println!("cargo:rustc-env=BUILD_NUMBER={}", std::env::var("BUILD_NUMBER").unwrap_or_default().trim());

    let lock = std::fs::read_to_string("Cargo.lock").unwrap_or_default();
    println!("cargo:rustc-env=SERENITY_VERSION={}", lock_version(&lock, "serenity"));
    println!("cargo:rustc-env=SONGBIRD_VERSION={}", lock_version(&lock, "songbird"));
    let rustc = Command::new(std::env::var("RUSTC").unwrap_or_else(|_| "rustc".into())).arg("--version").output().ok().and_then(|o| String::from_utf8(o.stdout).ok()).unwrap_or_default();
    println!("cargo:rustc-env=RUSTC_VERSION={}", rustc.trim());
    println!("cargo:rerun-if-changed=Cargo.lock");
    println!("cargo:rerun-if-changed=.git/HEAD");
    println!("cargo:rerun-if-env-changed=SHA");
    println!("cargo:rerun-if-env-changed=BUILD_NUMBER");
}
