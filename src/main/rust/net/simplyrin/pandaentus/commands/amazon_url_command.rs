use crate::classes::base_command::{Command, MatchType};
use crate::classes::panda_message_event::Ctx;
use async_trait::async_trait;

pub struct AmazonUrl;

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
