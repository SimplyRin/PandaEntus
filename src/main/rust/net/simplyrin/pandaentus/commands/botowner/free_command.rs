use crate::classes::base_command::{Command, Permission};
use crate::classes::panda_message_event::Ctx;
use crate::utils::util::{self, colors};
use async_trait::async_trait;
use super::*;

pub struct Free;

#[async_trait]
impl Command for Free {
    fn command(&self) -> &'static str {
        "!free"
    }
    fn permission(&self) -> Permission {
        Permission::BotOwner
    }
    fn dm(&self) -> bool {
        true
    }
    async fn execute(&self, ctx: &Ctx, _args: &[String]) {
        let (total, available, swap_total, swap_used) = tokio::task::spawn_blocking(|| {
            let mut system = sysinfo::System::new();
            system.refresh_memory();
            (system.total_memory(), system.available_memory(), system.total_swap(), system.used_swap())
        })
        .await
        .unwrap_or((0, 0, 0, 0));
        let used = total.saturating_sub(available);
        let swap_free = swap_total.saturating_sub(swap_used);
        let e = CreateEmbed::new()
            .colour(c(colors::YELLOW))
            .author(CreateEmbedAuthor::new("Ram usage"))
            .field("Total", util::format_size(total as f64), true)
            .field("Used", util::format_size(used as f64), true)
            .field("Free", util::format_size(available as f64), true)
            .field("Swap Total", util::format_size(swap_total as f64), true)
            .field("Swap Used", util::format_size(swap_used as f64), true)
            .field("Swap Free", util::format_size(swap_free as f64), true);
        ctx.say_embed(e).await;
    }
}
