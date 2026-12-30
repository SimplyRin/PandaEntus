use crate::classes::base_command::{Command, Permission};
use crate::classes::panda_message_event::Ctx;
use crate::utils::util::{self, colors};
use async_trait::async_trait;
use super::*;

pub struct Disk;

#[async_trait]
impl Command for Disk {
    fn command(&self) -> &'static str {
        "!disk"
    }
    fn permission(&self) -> Permission {
        Permission::BotOwner
    }
    fn dm(&self) -> bool {
        true
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        // Bot を動かしているフォルダがあるディスク
        let (total, usable) = tokio::task::spawn_blocking(|| {
            let cwd = std::env::current_dir().and_then(|p| p.canonicalize()).unwrap_or_default();
            let disks = sysinfo::Disks::new_with_refreshed_list();
            disks.list().iter().filter(|d| cwd.starts_with(d.mount_point())).max_by_key(|d| d.mount_point().as_os_str().len()).map(|d| (d.total_space(), d.available_space())).unwrap_or((0, 0))
        })
        .await
        .unwrap_or((0, 0));
        let used = total.saturating_sub(usable);
        let percent = (used * 100).checked_div(total).unwrap_or(0);
        let color = if percent >= 80 {
            colors::RED
        } else if percent >= 60 {
            colors::YELLOW
        } else {
            colors::GREEN
        };
        let e = CreateEmbed::new()
            .colour(c(color))
            .author(CreateEmbedAuthor::new(format!("Disk usage ({percent}/100%)")))
            .field("Size", util::format_size(total as f64), true)
            .field("Used", util::format_size(used as f64), true)
            .field("Free", util::format_size(usable as f64), true);
        ctx.say_embed(e).await;
    }
}
