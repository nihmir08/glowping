//! Becomes `glowping` for servers: a single file that needs nothing else, neither a desktop nor libraries.

#[cfg(target_os = "linux")]
fn main() {
    use glowping_shared::cli::{self, Wish};

    let code = match cli::understand_terminal(std::env::args().skip(1)) {
        Wish::Live(live) => glowping_terminal::run(&live),
        Wish::Report(order) => cli::report(&order),
        Wish::Update => glowping_terminal::update::run(),
        Wish::Print(text) => {
            cli::print(&text, false);
            0
        }
        Wish::Wrong(text) => {
            cli::print(&text, true);
            2
        }
        // Only the program with a window knows these.
        Wish::Window(_) | Wish::Uninstall => 2,
    };
    std::process::exit(code);
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("This program is made for Linux. Here, glowping.com does the same.");
    std::process::exit(1);
}
