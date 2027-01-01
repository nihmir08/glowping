#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod alerts;
mod atlas;
mod background;
mod discord;
mod globalping;
mod load;
mod net;
#[cfg(target_os = "linux")]
#[path = "linux/mod.rs"]
mod system;
#[cfg(windows)]
#[path = "windows/mod.rs"]
mod system;
mod themes;
mod updates;
mod window;

use std::{
    hash::{DefaultHasher, Hash, Hasher},
    path::PathBuf,
    sync::Arc,
    thread,
    time::Duration,
};

use atlas::Atlas;
use background::Background;
use cli::Wish;
use glowping_core::{clean_target, judge_load, judge_outside, map::Found, Format, Look, Report, Statement};
use glowping_data::{Entry, History};
use glowping_probe::{dns, Knock};
use glowping_shared::{cli, languages, measure, past, settings, store, time};
use load::{Loaded, Loading, Step};
use measure::{Measure, Started, Summary, Update, INTERVAL};
use past::Past;
use serde::{Deserialize, Serialize};
use settings::{Care, Mode, Settings, View};
use store::{Recent, Store};
use system::{appearance, dialog, terminal, toast};
use tauri::{ipc::Channel, AppHandle, Manager, RunEvent, State, WebviewWindow};

/// The portable version has a file named `portable` next to the program and keeps everything in the folder `data` there.
fn portable_dir() -> Option<PathBuf> {
    // An AppImage unpacks itself somewhere else and says where it really is.
    let program = std::env::var_os("APPIMAGE").map_or_else(std::env::current_exe, |image| Ok(image.into())).ok()?;
    let dir = program.parent()?.to_path_buf();
    dir.join("portable").exists().then(|| dir.join("data"))
}

/// As in `tauri.conf.json`.
const IDENTIFIER: &str = "app.glowping.desktop";

/// Where everything is kept.
struct Folder(PathBuf);

/// `None` if the database cannot be opened. Measuring works all the same.
struct Archive(Option<Arc<History>>);

#[tauri::command]
async fn start(app: AppHandle, host: String, v6: bool, updates: Channel<Update>) -> Result<Started, &'static str> {
    let begin = move || {
        let listener = Arc::new(move |update| drop(updates.send(update)));
        let started = app.state::<Measure>().start(&host, v6, INTERVAL, Some(listener));
        if let Ok(started) = &started {
            app.state::<Store>().remember(&started.host, None, 0.0);
        }
        started
    };
    tauri::async_runtime::spawn_blocking(begin).await.unwrap_or(Err("name"))
}

/// A new window takes over a measurement that went on without one.
#[tauri::command]
fn attach(id: u64, updates: Channel<Update>, measure: State<Measure>) -> bool {
    measure.attach(id, Arc::new(move |update| drop(updates.send(update))))
}

fn remember(store: &Store, summary: Option<Summary>) {
    if let Some((host, average, loss)) = summary {
        store.remember(&host, average, loss);
    }
}

/// Ends a measurement. Its results can still be shared until it is closed.
#[tauri::command]
fn stop(id: u64, measure: State<Measure>, store: State<Store>) {
    remember(&store, measure.stop(id));
}

#[tauri::command]
fn close(id: u64, measure: State<Measure>, store: State<Store>) {
    remember(&store, measure.close(id));
}

#[tauri::command]
fn recent(store: State<Store>) -> Vec<Recent> {
    store.recent()
}

#[tauri::command]
fn forget(host: String, store: State<Store>) -> Vec<Recent> {
    store.forget(&host);
    store.recent()
}

/// A measurement in a tab or one from the history.
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Source {
    Live(u64),
    Past(i64),
}

/// The report together with the point in time it belongs to.
fn report_of(app: &AppHandle, source: Source) -> Option<(Report, i64)> {
    match source {
        Source::Live(id) => app.state::<Measure>().report(id).map(|report| (report, time::now())),
        Source::Past(id) => {
            let texts = app.state::<Arc<Settings>>().texts();
            let past = Past::load(app.state::<Archive>().0.as_ref()?, id, &texts)?;
            let began = past.began();
            Some((past.report(&texts)?, began))
        }
    }
}

#[tauri::command]
async fn report(app: AppHandle, source: Source, format: Format) -> Option<String> {
    let texts = app.state::<Arc<Settings>>().texts();
    Some(report_of(&app, source)?.0.write(format, &texts))
}

/// Asks where to save and writes the file. The extension decides the format. `false` if it was canceled.
#[tauri::command]
async fn save(app: AppHandle, window: WebviewWindow, source: Source) -> Result<bool, String> {
    let texts = app.state::<Arc<Settings>>().texts();
    let Some((report, at)) = report_of(&app, source) else { return Ok(false) };
    let safe: String = report.host.chars().map(|c| if c.is_alphanumeric() || ".-_".contains(c) { c } else { '-' }).collect();
    let page = texts.plain("core.file.page");
    let name = format!("{safe} {}.html", time::file_name(at));
    let kinds = [(page.as_str(), "html"), ("CSV (Excel)", "csv"), ("JSON", "json"), ("WinMTR (Text)", "txt")];
    let Some(mut path) = dialog::save_file(&window, &name, &kinds)? else {
        return Ok(false);
    };
    let format = path.extension().and_then(|end| Format::from_extension(end.to_str()?));
    if format.is_none() {
        path.as_mut_os_string().push(".html");
    }
    std::fs::write(path, report.write(format.unwrap_or(Format::Html), &texts))
        .map(|()| true)
        .map_err(|error| error.to_string())
}

#[tauri::command]
async fn history(app: AppHandle, filter: String, before: Option<i64>) -> Vec<Entry> {
    const PAGE: u32 = 100;
    let archive = app.state::<Archive>();
    archive
        .0
        .as_ref()
        .and_then(|history| history.list(filter.trim(), before.unwrap_or(i64::MAX), PAGE).ok())
        .unwrap_or_default()
}

#[tauri::command]
async fn past(app: AppHandle, id: i64) -> Option<Past> {
    Past::load(app.state::<Archive>().0.as_ref()?, id, &app.state::<Arc<Settings>>().texts())
}

/// Deletes one measurement from the history, or all of them.
#[tauri::command]
async fn erase(app: AppHandle, id: Option<i64>) {
    if let Some(history) = &app.state::<Archive>().0 {
        let _ = match id {
            Some(id) => history.delete(id),
            None => history.clear(i64::MAX),
        };
    }
}

/// Changes the language (`None` follows Windows) and returns everything the window says in it.
#[tauri::command]
fn speak(language: Option<String>, settings: State<Arc<Settings>>) -> window::Spoken {
    settings.set_language(language);
    settings.texts().into()
}

/// Remembers how measurements are shown.
#[tauri::command]
fn prefer(view: View, settings: State<Arc<Settings>>) {
    settings.set_view(view);
}

/// Saves what to do while nobody is looking. Errors are keys that the interface translates.
#[tauri::command]
fn care(care: Care, settings: State<Arc<Settings>>) -> Result<(), &'static str> {
    if !care.discord.is_empty() && !discord::valid(&care.discord) {
        return Err("address");
    }
    settings.set_care(care);
    Ok(())
}

/// `false` if Windows does not show messages of Glowping.
#[tauri::command]
fn messages_allowed(app: AppHandle) -> bool {
    toast::allowed(&app)
}

#[tauri::command]
fn open_message_settings() {
    toast::open_settings();
}

/// Sends a greeting, so that the user sees whether the webhook works.
#[tauri::command]
async fn try_discord(app: AppHandle, webhook: String) -> Result<(), &'static str> {
    if !discord::valid(&webhook) {
        return Err("address");
    }
    let texts = app.state::<Arc<Settings>>().texts();
    let message = discord::Message {
        webhook,
        kind: discord::Kind::Good,
        title: texts.plain("core.discord.title"),
        text: texts.plain("core.discord.text"),
        at: time::now(),
    };
    discord::send(&message).await
}

#[derive(Serialize)]
struct Door {
    port: u16,
    state: &'static str,
    /// Milliseconds if it is open.
    time: Option<f32>,
}

/// Is somebody listening on these ports? All are tried at the same time.
#[tauri::command]
async fn knock(host: String, v6: bool, ports: Vec<u16>) -> Result<Vec<Door>, &'static str> {
    const MOST: usize = 16;
    const PATIENCE: Duration = Duration::from_secs(4);
    let work = move || {
        let host = clean_target(&host).ok_or("input")?;
        let found = dns::resolve(&host).map_err(|_| "name")?;
        let address = found.iter().find(|address| address.ip.is_ipv6() == v6).or(found.first()).copied().ok_or("name")?;
        let tries: Vec<_> = ports
            .into_iter()
            .take(MOST)
            .map(|port| (port, thread::spawn(move || glowping_probe::knock(address, port, PATIENCE))))
            .collect();
        Ok(tries
            .into_iter()
            .map(|(port, result)| {
                let (state, time) = match result.join().unwrap_or(Knock::Silent) {
                    Knock::Open(ms) => ("open", Some(ms)),
                    Knock::Closed => ("closed", None),
                    Knock::Silent => ("silent", None),
                };
                Door { port, state, time }
            })
            .collect())
    };
    tauri::async_runtime::spawn_blocking(work).await.unwrap_or(Err("name"))
}

/// Lets servers elsewhere ping the target of a measurement and compares.
#[tauri::command]
async fn outside(app: AppHandle, id: u64, progress: Channel<Vec<Look>>) -> Result<Statement, &'static str> {
    let (ip, _) = app.state::<Measure>().state(id).ok_or("failed")?;
    let looks = globalping::ask(ip, |looks| drop(progress.send(looks.to_vec()))).await?;
    let (_, state) = app.state::<Measure>().state(id).ok_or("failed")?;
    Ok(judge_outside(&looks, &state, &app.state::<Arc<Settings>>().texts()))
}

#[derive(Serialize)]
struct LoadResult {
    #[serde(flatten)]
    phases: Loaded,
    statement: Statement,
}

/// Fills the line and watches what the ping does. `id` is the measurement whose target is pinged.
#[tauri::command]
async fn load(app: AppHandle, id: Option<u64>, progress: Channel<Step>) -> Result<LoadResult, &'static str> {
    let measure = app.state::<Measure>();
    let loading = app.state::<Arc<Loading>>().inner().clone();
    let phases = load::run(&measure, loading, measure.answering(id), |step| drop(progress.send(step))).await?;
    let statement = judge_load(&phases.idle, &phases.down, &phases.up, &app.state::<Arc<Settings>>().texts());
    Ok(LoadResult { phases, statement })
}

#[tauri::command]
fn stop_load(loading: State<Arc<Loading>>) {
    loading.stop();
}

#[tauri::command]
async fn themes(app: AppHandle) -> Vec<themes::Entry> {
    themes::all(&app)
}

/// Changes the look: a theme from the list, or an empty text for the one of Windows.
#[tauri::command]
fn wear(app: AppHandle, theme: String, mode: Option<Mode>) {
    themes::PLAIN.store(false, std::sync::atomic::Ordering::Relaxed);
    app.state::<Arc<Settings>>().set_look(theme, mode);
    themes::apply(&app);
}

#[tauri::command]
fn open_themes(app: AppHandle) {
    themes::open_folder(&app);
}

#[tauri::command]
fn atlas(atlas: State<Atlas>) -> atlas::State {
    atlas.state()
}

/// Where the stations are, one answer each.
#[tauri::command]
async fn locate(app: AppHandle, stations: Vec<atlas::Station>) -> Vec<Option<Found>> {
    app.state::<Atlas>().locate(&stations)
}

/// Fetches the data for the map; `progress` gets the share, 0 to 1.
#[tauri::command]
async fn fetch_atlas(app: AppHandle, progress: Channel<f32>) -> Result<(), &'static str> {
    app.state::<Atlas>().fetch(|share| drop(progress.send(share))).await
}

#[tauri::command]
fn remove_atlas(atlas: State<Atlas>) {
    atlas.remove();
}

/// Puts a picture into the clipboard where the page itself cannot do it. The request consists of a PNG and nothing else.
#[cfg(target_os = "linux")]
#[tauri::command]
fn copy_picture(request: tauri::ipc::Request) -> bool {
    matches!(request.body(), tauri::ipc::InvokeBody::Raw(png) if system::clipboard::set_picture(png))
}

/// Opens one of the few websites Glowping refers to.
#[tauri::command]
fn visit(place: String) {
    if let Some(page) = match place.as_str() {
        "places" => Some("https://db-ip.com"),
        "project" => Some("https://github.com/nihmir08/glowping"),
        "licenses" => Some("https://github.com/nihmir08/glowping/blob/main/THIRD-PARTY-LICENSES.md"),
        _ => None,
    } {
        toast::open(page);
    }
}

/// Switches the command `glowping` in terminals on or off. Returns whether it is there now.
#[tauri::command]
fn terminal(wanted: bool) -> bool {
    terminal::set(wanted);
    terminal::active() == Some(true)
}

/// Makes the window small, with room for so many targets. `None` brings the full one back. Either way it is hidden
/// until the interface calls `ready`.
#[tauri::command]
fn mini(rows: Option<u32>, window: WebviewWindow) -> Result<(), String> {
    rows.map_or_else(|| window::expand(&window), |rows| window::shrink(&window, rows))
        .map_err(|error| error.to_string())
}

/// The interface has drawn its first picture, or the first one in a new shape.
#[tauri::command]
fn ready(window: WebviewWindow) {
    window::reveal(&window);
}

fn main() {
    let open = match cli::understand(std::env::args().skip(1)) {
        // Over SSH there is no desktop.
        #[cfg(target_os = "linux")]
        Wish::Window(open) if ["DISPLAY", "WAYLAND_DISPLAY"].iter().all(|name| std::env::var_os(name).is_none()) => {
            let Some(open) = open else { return cli::print(&cli::help(), false) };
            let live = cli::Live {
                open,
                interval: INTERVAL,
                numeric: false,
            };
            std::process::exit(glowping_terminal::run(&live))
        }
        #[cfg(target_os = "linux")]
        Wish::Live(live) => std::process::exit(glowping_terminal::run(&live)),
        Wish::Window(open) => open,
        #[cfg(not(target_os = "linux"))]
        Wish::Live(live) => Some(live.open),
        Wish::Report(order) => std::process::exit(cli::report(&order)),
        Wish::Print(text) => return cli::print(&text, false),
        Wish::Wrong(text) => {
            cli::print(&text, true);
            std::process::exit(2);
        }
        Wish::Update => std::process::exit(2),
        Wish::Uninstall => {
            terminal::set(false);
            return toast::forget(IDENTIFIER);
        }
    };

    system::prepare();
    #[cfg(target_os = "linux")]
    system::permission::ensure(&languages::choose(None, None));
    themes::PLAIN.store(std::env::args().any(|arg| arg == "--no-theme"), std::sync::atomic::Ordering::Relaxed);
    let mut context = tauri::generate_context!();
    if let Some(dir) = portable_dir() {
        // Every portable copy is a program of its own: it must not hand its targets to the window of another one.
        let mut hasher = DefaultHasher::new();
        dir.hash(&mut hasher);
        // Names on the bus of Linux must not begin with a digit.
        let letter = if cfg!(windows) { "" } else { "p" };
        context.config_mut().identifier = format!("app.glowping.portable.{letter}{:x}", hasher.finish());
    }
    let identifier = context.config().identifier.clone();
    system::pass_on_token(&identifier);
    let builder = tauri::Builder::default();
    #[cfg(windows)]
    let builder = builder.plugin(tauri_plugin_dialog::init());
    builder
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            // Started once more: a new target goes into the window that is already open.
            let open = match cli::understand(args.into_iter().skip(1)) {
                Wish::Window(open) => open,
                _ => None,
            };
            system::receive_token(&app.config().identifier);
            window::come_back(app, window::Wish { open, focus: None });
        }))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            start,
            stop,
            close,
            recent,
            forget,
            report,
            save,
            #[cfg(target_os = "linux")]
            copy_picture,
            history,
            past,
            erase,
            speak,
            prefer,
            mini,
            ready,
            attach,
            care,
            try_discord,
            messages_allowed,
            open_message_settings,
            knock,
            outside,
            load,
            stop_load,
            atlas,
            locate,
            fetch_atlas,
            remove_atlas,
            visit,
            terminal,
            updates::look_for_update,
            updates::install_update,
            themes,
            wear,
            open_themes
        ])
        .setup(move |app| {
            system::installer::clean_up();
            // This is the first one, so nobody else needs it.
            system::receive_token(&identifier);
            let dir = portable_dir().map_or_else(|| app.path().app_local_data_dir(), Ok)?;
            app.manage(Store::open(dir.clone()));
            app.manage(Folder(dir.clone()));
            app.manage(Atlas::new(&dir));
            let settings = Arc::new(Settings::load(Some(&dir)));
            app.manage(settings.clone());
            let history = History::open(&dir.join("history.db")).ok().map(Arc::new);
            app.manage(Archive(history.clone()));
            app.manage(Measure::new(settings, history)?);
            app.manage(window::Mini::default());
            app.manage(Background::default());
            app.manage(Arc::new(Loading::default()));
            window::open(app.handle(), window::Wish { open, focus: None })?;
            alerts::keep_watch(app.handle().clone())?;
            themes::follow(app.handle().clone())?;
            appearance::follow_accent(app.handle().clone());
            Ok(())
        })
        .build(context)
        .expect("Glowping could not start")
        .run(|app, event| match event {
            // The last window is gone. In the background that is no reason to end.
            RunEvent::ExitRequested { code: None, api, .. } if background::active(app) => api.prevent_exit(),
            RunEvent::Exit if portable_dir().is_some() => toast::withdraw(app),
            _ => {}
        });
}
