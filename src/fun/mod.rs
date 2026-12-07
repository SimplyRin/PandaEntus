//! ネタ系のコマンド。

use crate::command::Command;
use std::sync::Arc;

mod amazon;
mod dab;
mod ojichat;
mod outen;
mod same;
mod yoshi;

pub fn commands() -> Vec<Arc<dyn Command>> {
    vec![
        Arc::new(same::Same),
        Arc::new(yoshi::Yoshi),
        Arc::new(dab::Dab),
        Arc::new(outen::Outen),
        Arc::new(amazon::AmazonUrl),
        Arc::new(ojichat::Ojichat),
    ]
}
