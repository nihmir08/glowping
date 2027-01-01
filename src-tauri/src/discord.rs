//! Messages to a Discord channel through a webhook the user has created there.

use std::{
    sync::mpsc::{channel, Sender},
    thread,
    time::Duration,
};

use serde_json::{json, Value};

use crate::{
    net::{self, Offline},
    time,
};

/// The colors Discord itself uses for these states.
const RED: u32 = 0x00da_373c;
const YELLOW: u32 = 0x00f0_b232;
const GREEN: u32 = 0x0023_a559;
/// If the line was down, the message about the end is sent as soon as it is back.
const TRIES: u32 = 60;
const PAUSE: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Bad,
    Warn,
    Good,
}

pub struct Message {
    pub webhook: String,
    pub kind: Kind,
    pub title: String,
    pub text: String,
    /// Milliseconds since 1970.
    pub at: i64,
}

/// Only real webhooks, so that a mistyped address does not get messages meant for somebody else. This computer itself
/// is allowed as well: that is where tests listen.
pub fn valid(url: &str) -> bool {
    if let Some(rest) = url.strip_prefix("http://127.0.0.1:") {
        return rest.split('/').next().is_some_and(|port| port.parse::<u16>().is_ok());
    }
    let Some((host, path)) = url.strip_prefix("https://").and_then(|rest| rest.split_once('/')) else {
        return false;
    };
    let host = host.strip_prefix("canary.").or(host.strip_prefix("ptb.")).unwrap_or(host);
    let mut parts = path
        .split('/')
        .skip_while(|part| *part == "api" || part.strip_prefix('v').is_some_and(|version| version.parse::<u8>().is_ok()));
    let id = (parts.next() == Some("webhooks"))
        .then(|| parts.next())
        .flatten()
        .is_some_and(|id| id.parse::<u64>().is_ok());
    let token = parts
        .next()
        .is_some_and(|token| token.len() > 20 && token.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
    matches!(host, "discord.com" | "discordapp.com") && path.starts_with("api/") && id && token && parts.next().is_none()
}

fn body(message: &Message) -> Value {
    let color = match message.kind {
        Kind::Bad => RED,
        Kind::Warn => YELLOW,
        Kind::Good => GREEN,
    };
    json!({
        "username": "Glowping",
        "embeds": [{ "title": message.title, "description": message.text, "color": color, "timestamp": time::utc(message.at) }],
        // Names of targets must not ping anybody.
        "allowed_mentions": { "parse": [] },
    })
}

/// Errors are keys that the interface translates.
pub async fn send(message: &Message) -> Result<(), &'static str> {
    match net::post(&message.webhook, &body(message)).await {
        Ok((200..=299, _)) => Ok(()),
        Ok((401 | 403 | 404, _)) => Err("gone"),
        Ok((429, _)) => Err("busy"),
        Ok(_) => Err("failed"),
        Err(Offline) => Err("offline"),
    }
}

/// Sends messages one after the other without holding anybody up.
pub fn courier() -> std::io::Result<Sender<Message>> {
    let (sender, messages) = channel::<Message>();
    thread::Builder::new().name("discord".into()).spawn(move || {
        for message in messages {
            // News about a beginning are worthless later, and the message about the end tells everything.
            let tries = if message.kind == Kind::Good { TRIES } else { 1 };
            for _ in 0..tries {
                match tauri::async_runtime::block_on(send(&message)) {
                    Err("offline" | "busy") => thread::sleep(PAUSE),
                    _ => break,
                }
            }
        }
    })?;
    Ok(sender)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_webhooks_only() {
        let token = "abcDEF123-_abcDEF123-_abcDEF123";
        for url in [
            format!("https://discord.com/api/webhooks/123456789012345678/{token}"),
            format!("https://canary.discord.com/api/v10/webhooks/1/{token}"),
            format!("https://discordapp.com/api/webhooks/1/{token}"),
            "http://127.0.0.1:8080/hook".into(),
        ] {
            assert!(valid(&url), "{url}");
        }
        for url in [
            String::new(),
            "discord.com".into(),
            format!("http://discord.com/api/webhooks/1/{token}"),
            format!("https://discord.com.example.org/api/webhooks/1/{token}"),
            format!("https://example.org/api/webhooks/1/{token}"),
            format!("https://discord.com/api/webhooks/abc/{token}"),
            format!("https://discord.com/webhooks/1/{token}"),
            "https://discord.com/api/webhooks/1/".into(),
            format!("https://discord.com/api/webhooks/1/{token}/slack"),
            "https://discord.com/channels/1/2".into(),
            "http://127.0.0.1.example.org/".into(),
        ] {
            assert!(!valid(&url), "{url}");
        }
    }
}
