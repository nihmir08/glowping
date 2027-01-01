//! Becomes `glowping.com` next to `glowping.exe`.
//!
//! Windows does not let a console wait for a program with a window: the prompt would come back before the table is
//! printed. A `.com` file is found before the `.exe` of the same name, so typing `glowping` starts this little program.
//! It passes everything on and waits, unless the window opens.

use std::{
    process::{exit, Command},
    thread::sleep,
    time::Duration,
};

/// Wrong usage is reported within this time.
const PATIENCE: (u32, Duration) = (20, Duration::from_millis(25));

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let printing = args
        .iter()
        .any(|arg| matches!(arg.as_str(), "-r" | "--report" | "-h" | "--help" | "/?" | "-V" | "--version"));
    let program = std::env::current_exe().map(|own| own.with_file_name("glowping.exe"));
    let mut child = match program.and_then(|program| Command::new(program).args(&args).spawn()) {
        Ok(child) => child,
        Err(error) => {
            eprintln!("glowping.exe could not be started: {error}");
            exit(1);
        }
    };
    if printing {
        exit(child.wait().ok().and_then(|status| status.code()).unwrap_or(1));
    }
    for _ in 0..PATIENCE.0 {
        if let Ok(Some(status)) = child.try_wait() {
            exit(status.code().unwrap_or(1));
        }
        sleep(PATIENCE.1);
    }
}
