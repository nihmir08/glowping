//! Some systems let nobody but the administrator ping. Our packages change that when they are installed; an AppImage cannot,
//! so it asks once.

use std::process::{exit, Command};

use glowping_core::Texts;
use gtk::{prelude::*, ButtonsType, DialogFlags, MessageDialog, MessageType, ResponseType, Window};

const SETTING: &str = "net.ipv4.ping_group_range = 0 2147483647";
const FILE: &str = "/etc/sysctl.d/60-ping.conf";

/// Returns as soon as pinging is possible, and ends the program if the user does not want that.
pub fn ensure(texts: &Texts) {
    if glowping_probe::allowed() || gtk::init().is_err() {
        return;
    }
    let say = |key: &str| texts.plain(&format!("core.ping.{key}"));
    let quit = texts.plain("core.background.quit");
    if !ask(&say("title"), &say("text"), &[(&quit, ResponseType::Cancel), (&say("allow"), ResponseType::Accept)]) {
        exit(1);
    }
    let change = format!("echo '{SETTING}' > {FILE} && sysctl -q -p {FILE}");
    let _ = super::unpacked(Command::new("pkexec")).args(["sh", "-c", &change]).status();
    if !glowping_probe::allowed() {
        let text = format!("{}\n\necho '{SETTING}' | sudo tee {FILE}\nsudo sysctl -p {FILE}", say("failed"));
        ask(&say("title"), &text, &[(&quit, ResponseType::Cancel)]);
        exit(1);
    }
}

fn ask(title: &str, text: &str, buttons: &[(&str, ResponseType)]) -> bool {
    let dialog = MessageDialog::new(None::<&Window>, DialogFlags::MODAL, MessageType::Info, ButtonsType::None, title);
    dialog.set_title("Glowping");
    dialog.set_secondary_text(Some(text));
    buttons.iter().for_each(|(label, answer)| drop(dialog.add_button(label, *answer)));
    dialog.set_default_response(ResponseType::Accept);
    let answer = dialog.run();
    // SAFETY: Nobody uses it afterwards.
    unsafe { dialog.destroy() };
    while gtk::events_pending() {
        gtk::main_iteration();
    }
    answer == ResponseType::Accept
}
