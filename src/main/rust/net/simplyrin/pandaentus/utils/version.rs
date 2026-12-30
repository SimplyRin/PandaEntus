//! ビルド情報 (build.rs が埋め込む)

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const BUILD_TIME: &str = env!("BUILD_TIME");
/// リリースのタグの番号 (v123 の 123)。開発者ビルドでは空
pub const BUILD_NUMBER: &str = env!("BUILD_NUMBER");
pub const GIT_SHA: &str = env!("GIT_SHA");
pub const SERENITY_VERSION: &str = env!("SERENITY_VERSION");
pub const SONGBIRD_VERSION: &str = env!("SONGBIRD_VERSION");
pub const RUSTC_VERSION: &str = env!("RUSTC_VERSION");
