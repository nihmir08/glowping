//! Watches over all running measurements and tells the user about trouble: through Windows if Glowping is not in front,
//! and through Discord if a webhook is set.

use std::{sync::Arc, thread, time::Duration};

use glowping_core::{Level, News, Watch};
use tauri::{AppHandle, Manager};

use crate::{
    background,
    discord::{self, Kind, Message},
    load::Loading,
    measure::Measure,
    settings::Settings,
    time, toast, window,
};

const INTERVAL: Duration = Duration::from_secs(2);

pub fn keep_watch(app: AppHandle) -> std::io::Result<()> {
    let courier = discord::courier()?;
    thread::Builder::new().name("watch".into()).spawn(move || {
        let mut watch = Watch::default();
        loop {
            thread::sleep(INTERVAL);
            // During a load test the line is supposed to suffer.
            if app.state::<Arc<Loading>>().running() {
                continue;
            }
            let seen = app.state::<Measure>().seen();
            for news in watch.look(time::now(), &seen) {
                let settings = app.state::<Arc<Settings>>();
                let (care, texts) = (settings.care(), settings.texts());
                let (title, text) = news.write(&texts, time::clock);
                if care.notify && !window::in_sight(&app) {
                    let _ = toast::show(&app, &title, &text, &tag(&news), news.ids.first().copied(), news.until.is_some());
                }
                if !care.discord.is_empty() {
                    let kind = match (news.until, news.statement.level) {
                        (Some(_), _) => Kind::Good,
                        (None, Level::Bad) => Kind::Bad,
                        (None, _) => Kind::Warn,
                    };
                    let message = Message {
                        webhook: care.discord,
                        kind,
                        title,
                        text,
                        at: news.until.unwrap_or(news.since),
                    };
                    let _ = courier.send(message);
                }
            }
            if background::active(&app) {
                background::reflect(&app, &seen);
            }
        }
    })?;
    Ok(())
}

/// The end replaces the beginning in the notification center.
fn tag(news: &News) -> String {
    format!("trouble-{}", news.ids.first().copied().unwrap_or_default())
}
