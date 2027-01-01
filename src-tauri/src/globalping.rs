//! Lets servers elsewhere in the world ping the target, through the free service globalping.io. That tells the address of
//! the target to the service, so it only happens when the user presses the button.

use std::{net::IpAddr, time::Duration};

use glowping_core::Look;
use serde_json::{json, Value};
use windows_sys::Win32::Globalization::GetUserDefaultGeoName;

use crate::net;

const SERVICE: &str = "https://api.globalping.io/v1/measurements";
const PACKETS: u32 = 16;
const PAUSE: Duration = Duration::from_millis(600);
const ROUNDS: u32 = 60;

/// The country set in Windows, two letters.
fn country() -> String {
    let mut name = [0u16; 8];
    // SAFETY: The buffer is passed with its real size.
    let length = unsafe { GetUserDefaultGeoName(name.as_mut_ptr(), name.len() as i32) };
    // The length includes the end mark. Regions larger than a country are numbers.
    let name = String::from_utf16_lossy(&name[..usize::try_from(length - 1).unwrap_or(0).min(8)]);
    if name.len() == 2 {
        name
    } else {
        "DE".into()
    }
}

/// Close to home first, including ordinary home connections, then further and further away.
fn places(home: &str) -> Value {
    let mut places = vec![
        json!({ "country": home, "tags": ["eyeball-network"], "limit": 2 }),
        json!({ "country": home, "tags": ["datacenter-network"], "limit": 1 }),
    ];
    places.extend(
        ["NL", "DE", "GB"]
            .into_iter()
            .filter(|country| *country != home)
            .take(2)
            .map(|country| json!({ "country": country, "limit": 1 })),
    );
    if home != "US" {
        places.push(json!({ "country": "US", "limit": 1 }));
    }
    places.push(json!({ "continent": "AS", "limit": 1 }));
    Value::Array(places)
}

fn read(result: &Value) -> Look {
    let text = |name: &str| result["probe"][name].as_str().unwrap_or_default().to_string();
    let (state, stats) = (&result["result"]["status"], &result["result"]["stats"]);
    let number = |name: &str| stats[name].as_f64().map(|value| value as f32);
    Look {
        country: text("country"),
        city: text("city"),
        network: text("network"),
        // A server that could not send anything says nothing about the target.
        loss: number("loss").filter(|_| state == "finished" && number("total").is_some_and(|total| total > 0.0)),
        average: number("avg"),
    }
}

/// Asks and passes on what is known so far again and again until everybody has answered. Errors are keys that the
/// interface translates.
pub async fn ask(target: IpAddr, mut progress: impl FnMut(&[Look])) -> Result<Vec<Look>, &'static str> {
    let order = json!({
        "type": "ping", "target": target, "locations": places(&country()), "inProgressUpdates": true, "measurementOptions": { "packets": PACKETS },
    });
    let (status, answer) = net::post(SERVICE, &order).await.map_err(|_| "offline")?;
    let id = match status {
        202 => answer["id"].as_str().ok_or("failed")?,
        // Everybody may ask a few hundred servers per hour.
        429 => return Err("busy"),
        400 => return Err("private"),
        _ => return Err("failed"),
    };
    let address = format!("{SERVICE}/{id}");
    for _ in 0..ROUNDS {
        tokio::time::sleep(PAUSE).await;
        // A single failed question does not matter, the next one follows at once.
        let Ok((200, answer)) = net::get(&address).await else { continue };
        let looks: Vec<Look> = answer["results"].as_array().map(|results| results.iter().map(read).collect()).unwrap_or_default();
        progress(&looks);
        if answer["status"] != "in-progress" {
            return Ok(looks);
        }
    }
    Err("failed")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_results() {
        let result =
            |status: &str, stats: Value| json!({ "probe": { "country": "DE", "city": "Hamburg", "network": "Deutsche Telekom" }, "result": { "status": status, "stats": stats } });
        let look = read(&result("finished", json!({ "loss": 6.25, "avg": 7.6, "total": 16 })));
        assert_eq!((look.city.as_str(), look.loss, look.average), ("Hamburg", Some(6.25), Some(7.6)));
        assert_eq!(read(&result("finished", json!({ "loss": 100, "avg": null, "total": 16 }))).loss, Some(100.0));
        assert_eq!(read(&result("in-progress", Value::Null)).loss, None);
        assert_eq!(read(&result("failed", json!({ "loss": 100, "total": 0 }))).loss, None);
    }

    #[test]
    fn asks_around_the_own_country() {
        let all = places("DE");
        assert_eq!(all.as_array().map(Vec::len), Some(6));
        assert!(!places("US").to_string().contains(r#""country":"US","limit":1}"#) || places("US").as_array().map(Vec::len) == Some(5));
        assert!(country().len() == 2);
    }
}
