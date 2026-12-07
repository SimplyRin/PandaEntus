//! ビルド情報 (build.rs が埋め込む)

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const BUILD_TIME: &str = env!("BUILD_TIME");
pub const GIT_SHA: &str = env!("GIT_SHA");
pub const SERENITY_VERSION: &str = env!("SERENITY_VERSION");
pub const SONGBIRD_VERSION: &str = env!("SONGBIRD_VERSION");
pub const RUSTC_VERSION: &str = env!("RUSTC_VERSION");
