//! The launcher window and its state.
//!
//! All of this runs on the GTK main thread. Work that can block (the file
//! index and file search) runs on worker threads through
//! `gio::spawn_blocking`, and only plain data comes back.

mod style;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gtk4::prelude::*;
use gtk4::{gdk, gio, glib, pango};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};

use crate::config::{self, Config};
use crate::ipc::{Reply, Request};
use crate::providers::{self, Catalog, files};
use crate::search::{ActionKind, Builtin, Icon, Item, View};
use crate::storage::{self, Storage, Usage, UserData};
use crate::{actions, hyprland, paths, theme};

pub const APP_ID: &str = "dev.tmploc.Tmploc";
/// The layer-shell namespace. Hyprland layer rules match on this name.
pub const LAYER_NAMESPACE: &str = "tmploc";

/// Rebuild the file index on show if it is older than this.
const INDEX_MAX_AGE: Duration = Duration::from_secs(10 * 60);
const FILE_RESULTS: usize = 30;
const EMOJI_RESULTS: usize = 240;
const PROCESS_RESULTS: usize = 200;
/// The pause in typing before an extension provider starts.
const EXTENSION_DELAY: Duration = Duration::from_millis(150);

/// A section title that lives as long as the program. Each title is kept one time.
const FILE_SEARCH_DELAY: Duration = Duration::from_millis(60);
const RELOAD_DELAY: Duration = Duration::from_millis(250);

struct Widgets {
    window: gtk4::ApplicationWindow,
    root: gtk4::Overlay,
    entry: gtk4::Entry,
    view_label: gtk4::Label,
    list: gtk4::ListBox,
    scroll: gtk4::ScrolledWindow,
    status: gtk4::Label,
    footer: gtk4::Box,
    count: gtk4::Label,
    actions_panel: gtk4::Box,
    actions_list: gtk4::ListBox,
    css: gtk4::CssProvider,
}

struct State {
    config: Config,
    config_error: Option<String>,
    catalog: Catalog,
    storage: Option<Storage>,
    user: UserData,
    /// Past queries, newest first.
    queries: Vec<String>,
    /// The position in `queries` while the user steps through them.
    query_pos: Option<usize>,
    theme_source: theme::Source,
    file_index: Arc<files::Index>,
    index_built: Option<Instant>,
    indexing: bool,
    results: Vec<Item>,
    /// Bumped on every query change. Late file results with an older value
    /// are dropped.
    generation: u64,
    /// The id of an item that waits for a second Enter.
    armed: Option<String>,
    /// A message for the footer, for example a launch error.
    message: Option<(String, bool)>,
    file_timer: Option<glib::SourceId>,
    /// Starts the extension provider after a short pause in typing.
    extension_timer: Option<glib::SourceId>,
    theme_timer: Option<glib::SourceId>,
    config_timer: Option<glib::SourceId>,
    apps_timer: Option<glib::SourceId>,
    monitors: Vec<gio::FileMonitor>,
    /// Tells when an app is installed or removed. GIO stops the monitor when
    /// the last reference goes, so keep one here.
    app_monitor: Option<gio::AppInfoMonitor>,
    /// The accent color, for match highlights.
    accent: String,
    view: View,
    /// The clipboard history, read when the clipboard view opens.
    clips: Vec<storage::Clip>,
    sampler: providers::sysinfo::Sampler,
    sys_lines: Vec<providers::sysinfo::Line>,
    /// Reads system information again while the system view is open.
    sys_source: Option<glib::SourceId>,
    /// The notes, read when the notes view opens.
    notes: Vec<providers::notes::Note>,
    /// The process list, read when the processes view opens.
    processes: Vec<providers::processes::Process>,
    /// The result of the last update check.
    update: crate::update::Saved,
    update_checking: bool,
    timer: crate::pomodoro::Timer,
    /// The source that fires when the timer ends.
    timer_source: Option<glib::SourceId>,
    /// Exchange rates, from the cache or a download.
    rates: Option<providers::currency::ExchangeRates>,
    rates_fetching: bool,
    watcher: Option<crate::clipboard::Watcher>,
}

pub struct Launcher {
    app: gtk4::Application,
    w: Widgets,
    state: RefCell<State>,
    layer_shell: bool,
    started: Instant,
    _hold: RefCell<Option<gio::ApplicationHoldGuard>>,
    suppress_change: Cell<bool>,
}

impl Launcher {
    pub fn new(app: &gtk4::Application, no_layer_shell: bool) -> Rc<Self> {
        let loaded = config::load();
        let storage = match Storage::open(&paths::database_file()) {
            Ok(s) => Some(s),
            Err(e) => {
                tracing::error!("cannot open the database, history is off: {e}");
                None
            }
        };
        let user = storage
            .as_ref()
            .and_then(|s| s.user_data().ok())
            .unwrap_or_default();
        let queries = storage
            .as_ref()
            .and_then(|s| s.queries().ok())
            .unwrap_or_default();
        let catalog = Catalog::load(&loaded.config);

        let layer_shell = !no_layer_shell && gtk4_layer_shell::is_supported();
        let w = build_widgets(app, layer_shell);

        let launcher = Rc::new(Self {
            app: app.clone(),
            w,
            state: RefCell::new(State {
                config: loaded.config,
                config_error: loaded.error,
                catalog,
                storage,
                user,
                queries,
                query_pos: None,
                theme_source: theme::Source::Fallback {
                    reason: "not loaded".into(),
                },
                file_index: Arc::new(files::Index::default()),
                index_built: None,
                indexing: false,
                results: Vec::new(),
                generation: 0,
                armed: None,
                message: None,
                file_timer: None,
                extension_timer: None,
                theme_timer: None,
                config_timer: None,
                apps_timer: None,
                monitors: Vec::new(),
                app_monitor: None,
                accent: String::new(),
                view: View::Main,
                clips: Vec::new(),
                processes: Vec::new(),
                notes: Vec::new(),
                sampler: providers::sysinfo::Sampler::default(),
                sys_lines: Vec::new(),
                sys_source: None,
                update: crate::update::Saved::load(),
                update_checking: false,
                timer: crate::pomodoro::Timer::Idle,
                timer_source: None,
                rates: providers::currency::load_cached(),
                rates_fetching: false,
                watcher: None,
            }),
            layer_shell,
            started: Instant::now(),
            _hold: RefCell::new(Some(app.hold())),
            suppress_change: Cell::new(false),
        });

        launcher.apply_theme();
        launcher.sync_clipboard_watcher();
        let this = Rc::clone(&launcher);
        app.connect_shutdown(move |_| {
            if let Some(watcher) = this.state.borrow_mut().watcher.take() {
                watcher.stop();
            }
        });
        launcher.connect_signals();
        launcher.schedule_update_checks();
        launcher.watch_files();
        launcher.rebuild_file_index();
        launcher
    }

    // ---- requests -------------------------------------------------------

    pub fn handle(self: &Rc<Self>, request: Request) -> Reply {
        match request {
            Request::Toggle => {
                if self.w.window.is_visible() {
                    self.hide();
                } else {
                    self.show();
                }
                Reply::Ok(String::new())
            }
            Request::Show => {
                self.show();
                Reply::Ok(String::new())
            }
            Request::Emoji => {
                self.show();
                self.set_view(View::Emoji);
                Reply::Ok(String::new())
            }
            Request::Clipboard => {
                self.show();
                self.set_view(View::Clipboard);
                Reply::Ok(String::new())
            }
            Request::Query(text) => {
                self.show();
                self.set_view(View::Main);
                self.w.entry.set_text(&text);
                self.w.entry.set_position(-1);
                Reply::Ok(String::new())
            }
            Request::Hide => {
                self.hide();
                Reply::Ok(String::new())
            }
            Request::Reload => {
                self.reload();
                match &self.state.borrow().config_error {
                    Some(e) => Reply::Error(format!("reloaded with default settings: {e}")),
                    None => Reply::Ok(String::new()),
                }
            }
            Request::Status => Reply::Ok(self.status()),
            Request::Quit => {
                let app = self.app.clone();
                glib::idle_add_local_once(move || app.quit());
                Reply::Ok(String::new())
            }
        }
    }

    pub fn show(self: &Rc<Self>) {
        if self.w.window.is_visible() {
            self.w.entry.grab_focus();
            return;
        }
        self.place_on_focused_monitor();
        self.close_actions();
        {
            let mut st = self.state.borrow_mut();
            let st = &mut *st;
            st.catalog.refresh_windows(&st.config);
            st.armed = None;
            st.message = st
                .config_error
                .clone()
                .map(|e| (format!("Settings error: {e}"), true));
        }
        self.set_view(View::Main);
        self.w.window.present();
        self.w.entry.grab_focus();

        let stale = self
            .state
            .borrow()
            .index_built
            .is_none_or(|t| t.elapsed() > INDEX_MAX_AGE);
        if stale {
            self.rebuild_file_index();
        }
    }

    pub fn hide(&self) {
        self.close_actions();
        self.w.window.set_visible(false);
    }

    pub fn reload(self: &Rc<Self>) {
        let loaded = config::load();
        let catalog = Catalog::load(&loaded.config);
        {
            let mut st = self.state.borrow_mut();
            st.config = loaded.config;
            st.config_error = loaded.error;
            st.catalog = catalog;
        }
        self.apply_theme();
        self.sync_clipboard_watcher();
        self.rebuild_file_index();
        if self.w.window.is_visible() {
            self.refresh_results();
        }
        tracing::info!("reloaded");
    }

    /// Starts or stops the clipboard watcher to match the settings.
    fn sync_clipboard_watcher(&self) {
        let mut st = self.state.borrow_mut();
        let enabled = st.config.clipboard.enabled;
        match (enabled, st.watcher.is_some()) {
            (true, false) => match crate::clipboard::Watcher::start() {
                Ok(w) => st.watcher = Some(w),
                Err(e) => {
                    tracing::error!("cannot start the clipboard watcher (wl-paste): {e}");
                    st.config_error
                        .get_or_insert_with(|| format!("Clipboard history: wl-paste failed: {e}"));
                }
            },
            (false, true) => {
                if let Some(w) = st.watcher.take() {
                    w.stop();
                }
            }
            (false, false) => crate::clipboard::stop_stale(),
            (true, true) => {}
        }
    }

    /// Reads the clipboard history again, after the old entries go.
    fn load_clips(&self) {
        let mut st = self.state.borrow_mut();
        let config = st.config.clipboard.clone();
        let clips = st.storage.as_ref().and_then(|s| {
            s.prune_clips(config.max_items, config.retention_days, storage::now())
                .and_then(|()| s.clips())
                .inspect_err(|e| tracing::warn!("cannot read the clipboard history: {e}"))
                .ok()
        });
        st.clips = clips.unwrap_or_default();
    }

    // ---- updates --------------------------------------------------------

    /// Background checks: the first one a short time after the start,
    /// then each hour if the interval has passed. A check never blocks
    /// the launcher; network errors go only to the log.
    fn schedule_update_checks(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        let tick = move || {
            let Some(this) = weak.upgrade() else {
                return glib::ControlFlow::Break;
            };
            let due = {
                let st = this.state.borrow();
                st.config.updates.check
                    && !crate::update::managed_by_nomarchy()
                    && !st.update_checking
                    && st
                        .update
                        .is_due(st.config.updates.interval_hours, storage::now())
            };
            if due {
                this.check_for_update(false);
            }
            glib::ControlFlow::Continue
        };
        let first = tick.clone();
        glib::timeout_add_seconds_local_once(20, move || {
            first();
        });
        glib::timeout_add_seconds_local(3600, tick);
    }

    fn check_for_update(self: &Rc<Self>, manual: bool) {
        let source = {
            let mut st = self.state.borrow_mut();
            let Some(source) = crate::update::Source::from_config(&st.config.updates) else {
                drop(st);
                if manual {
                    self.set_message(
                        "No release source is set. See [updates] in the settings",
                        true,
                    );
                }
                return;
            };
            st.update_checking = true;
            source
        };
        if manual {
            self.set_message("Looking for a new release…", false);
        }
        let this = Rc::clone(self);
        glib::spawn_future_local(async move {
            let result = gio::spawn_blocking(move || crate::update::check(&source)).await;
            let result = result.unwrap_or_else(|_| Err("The update check stopped".into()));
            let pending = {
                let mut st = this.state.borrow_mut();
                st.update_checking = false;
                if let Ok(check) = &result {
                    st.update.record(check, storage::now());
                    st.update.save();
                }
                st.update.pending().map(|r| r.version.clone())
            };
            match result {
                Err(e) => {
                    tracing::warn!("update check: {e}");
                    if manual {
                        this.set_message(e, true);
                    }
                }
                Ok(_) => {
                    tracing::info!("update check: {pending:?} available");
                    if manual {
                        match pending {
                            Some(v) => this.set_message(format!("tmploc {v} is available"), false),
                            None => this.set_message(
                                format!(
                                    "tmploc {} is the newest version",
                                    env!("CARGO_PKG_VERSION")
                                ),
                                false,
                            ),
                        }
                    }
                    let main_empty = {
                        let st = this.state.borrow();
                        st.view == View::Main
                    } && this.w.entry.text().trim().is_empty();
                    if main_empty && this.w.window.is_visible() {
                        this.refresh_results();
                    }
                }
            }
        });
    }

    /// The update item at the top of the empty main view.
    fn update_item(&self) -> Option<Item> {
        use crate::search::Action;
        if crate::update::managed_by_nomarchy() {
            return None;
        }
        let st = self.state.borrow();
        let release = st.update.pending()?;
        let mut actions = vec![
            Action::new(
                "Install Update",
                ActionKind::Builtin(Builtin::InstallUpdate),
            )
            .with_confirm(format!(
                "Push Enter again to install tmploc {}. tmploc restarts after the update",
                release.version
            )),
        ];
        if !release.notes.is_empty() {
            actions.push(Action::new(
                "Open Release Notes",
                ActionKind::OpenUri(release.notes.clone()),
            ));
        }
        actions.push(Action::new(
            "Skip This Version",
            ActionKind::Builtin(Builtin::SkipUpdate),
        ));
        Some(Item {
            id: "update:available".into(),
            title: format!("Update tmploc to {}", release.version),
            subtitle: format!("You have {}", env!("CARGO_PKG_VERSION")),
            icon: crate::search::Icon::Named("system-software-update"),
            category: crate::search::Category::Command,
            keywords: Vec::new(),
            actions,
            track_usage: false,
            confirm: None,
            sensitive: false,
            section: "Update",
        })
    }

    fn install_update(self: &Rc<Self>) -> Result<AfterAction, String> {
        use crate::update::{self, Method};
        let (release, source) = {
            let st = self.state.borrow();
            let release = st
                .update
                .pending()
                .cloned()
                .ok_or_else(|| "No update is available".to_owned())?;
            let source = update::Source::from_config(&st.config.updates)
                .ok_or_else(|| "No release source is set".to_owned())?;
            (release, source)
        };
        match update::method()? {
            Method::ReadOnly { exe } => Err(format!(
                "tmploc cannot replace {}. Install the update in the same way as this version",
                paths::display(&exe)
            )),
            Method::Package { package } => {
                // The package manager does the update in a terminal, so you
                // can see it and confirm it.
                let run = providers::scripts::Run {
                    title: "Update tmploc".into(),
                    argv: update::package_command(&package),
                    cwd: paths::expand_tilde("~"),
                    terminal: true,
                    output: crate::config::ScriptOutput::None,
                };
                actions::run_script(&run)?;
                Ok(AfterAction::Hide)
            }
            Method::Standalone { exe } => {
                self.set_message(format!("Downloading tmploc {}…", release.version), false);
                let this = Rc::clone(self);
                glib::spawn_future_local(async move {
                    let target = exe.clone();
                    let result =
                        gio::spawn_blocking(move || update::install(&source, &release, &target))
                            .await
                            .unwrap_or_else(|_| Err("The install stopped".into()));
                    if let Err(e) = result {
                        tracing::error!("update: {e}");
                        this.set_message(e, true);
                        return;
                    }
                    // The old binary (kept next to the new one) starts the
                    // new daemon after this one stops. If the new one does
                    // not start, it puts itself back. It is the old binary,
                    // so that a broken release cannot stop the rollback.
                    let spawned = std::process::Command::new(update::previous_path(&exe))
                        .arg("finish-update")
                        .arg(std::process::id().to_string())
                        .stdin(std::process::Stdio::null())
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null())
                        .spawn();
                    match spawned {
                        Ok(_) => this.app.quit(),
                        Err(e) => {
                            let _ = update::rollback(&exe);
                            this.set_message(format!("Could not start the new version: {e}"), true);
                        }
                    }
                });
                Ok(AfterAction::Stay)
            }
        }
    }

    // ---- system information ---------------------------------------------

    fn start_system_sampling(self: &Rc<Self>) {
        {
            let mut st = self.state.borrow_mut();
            st.sampler = providers::sysinfo::Sampler::default();
            st.sys_lines = st.sampler.sample();
        }
        // The first CPU and network values need a second sample.
        let weak = Rc::downgrade(self);
        let source = glib::timeout_add_local(std::time::Duration::from_secs(2), move || {
            let Some(this) = weak.upgrade() else {
                return glib::ControlFlow::Break;
            };
            if this.state.borrow().view != View::System || !this.w.window.is_visible() {
                this.state.borrow_mut().sys_source = None;
                return glib::ControlFlow::Break;
            }
            {
                let mut st = this.state.borrow_mut();
                st.sys_lines = st.sampler.sample();
            }
            // Do not change the list while the action panel is open.
            if !this.w.actions_panel.is_visible() {
                let selected = this.selected_index().unwrap_or(0);
                this.refresh_results();
                this.select(selected.min(this.result_count().saturating_sub(1)));
            }
            glib::ControlFlow::Continue
        });
        self.state.borrow_mut().sys_source = Some(source);
    }

    // ---- timer ----------------------------------------------------------

    /// Sets the timer and the source that fires when it ends.
    fn set_timer(self: &Rc<Self>, timer: crate::pomodoro::Timer) {
        use crate::pomodoro::Timer;
        let mut st = self.state.borrow_mut();
        if let Some(source) = st.timer_source.take() {
            source.remove();
        }
        st.timer = timer;
        if let Timer::Running { ends_at, .. } = timer {
            let delay = u32::try_from((ends_at - storage::now()).max(0)).unwrap_or(u32::MAX);
            let this = Rc::clone(self);
            st.timer_source = Some(glib::timeout_add_seconds_local_once(delay, move || {
                this.timer_done(timer);
            }));
        }
    }

    fn timer_done(self: &Rc<Self>, timer: crate::pomodoro::Timer) {
        use crate::pomodoro::{Phase, Timer};
        let notify = {
            let mut st = self.state.borrow_mut();
            // A different timer replaced this one.
            if st.timer != timer {
                return;
            }
            st.timer_source = None;
            st.timer = Timer::Idle;
            st.config.pomodoro.notify
        };
        if notify {
            let (title, body) = match timer.phase() {
                Some(Phase::Focus) => ("Focus session done", "Time for a break."),
                _ => ("Break done", "Time to focus again."),
            };
            actions::notify(title, body, false);
        }
        if self.w.window.is_visible() {
            self.refresh_results();
        }
    }

    fn timer_item(&self) -> Option<Item> {
        use crate::pomodoro::Timer;
        use crate::search::Action;
        let timer = self.state.borrow().timer;
        let text = timer.describe(storage::now())?;
        let mut actions = vec![match timer {
            Timer::Paused { .. } => {
                Action::new("Resume Timer", ActionKind::Builtin(Builtin::ResumeTimer))
            }
            _ => Action::new("Pause Timer", ActionKind::Builtin(Builtin::PauseTimer)),
        }];
        actions.push(Action::new(
            "Stop Timer",
            ActionKind::Builtin(Builtin::StopTimer),
        ));
        Some(Item {
            id: "timer".into(),
            title: text,
            subtitle: "Pomodoro timer".into(),
            icon: crate::search::Icon::Named("alarm-symbolic"),
            category: crate::search::Category::Command,
            keywords: Vec::new(),
            actions,
            track_usage: false,
            confirm: None,
            sensitive: false,
            section: "Timer",
        })
    }

    // ---- currency -------------------------------------------------------

    /// The currency result for a query. Starts a download of the rates if
    /// there are none or they are old.
    fn currency_item(self: &Rc<Self>, query: &str) -> Option<Item> {
        use providers::currency;
        let (item, fetch) = {
            let st = self.state.borrow();
            if st.view != View::Main || !st.config.providers.currency {
                return None;
            }
            let request = currency::parse(query)?;
            let default = currency::default_currency(&st.config.currency.default);
            let now = storage::now();
            let fetch = !st.rates_fetching && st.rates.as_ref().is_none_or(|r| r.is_stale(now));
            (currency::item(&request, default, st.rates.as_ref()), fetch)
        };
        if fetch {
            self.fetch_rates();
        }
        item
    }

    fn fetch_rates(self: &Rc<Self>) {
        self.state.borrow_mut().rates_fetching = true;
        let this = Rc::clone(self);
        glib::spawn_future_local(async move {
            let now = storage::now();
            let result = gio::spawn_blocking(move || providers::currency::fetch(now))
                .await
                .unwrap_or_else(|_| Err("The download stopped".into()));
            let had_rates = {
                let mut st = this.state.borrow_mut();
                st.rates_fetching = false;
                match result {
                    Ok(rates) => {
                        st.rates = Some(rates);
                        true
                    }
                    Err(e) => {
                        tracing::warn!("exchange rates: {e}");
                        // Keep the old rates. Do not try again at once.
                        if let Some(rates) = &mut st.rates {
                            rates.fetched = now - providers::currency::REFRESH_AFTER + 600;
                        }
                        st.rates.is_some()
                    }
                }
            };
            if this.w.window.is_visible() && this.state.borrow().view == View::Main {
                if had_rates {
                    this.refresh_results();
                } else {
                    this.set_message("Could not download the exchange rates", true);
                }
            }
        });
    }

    fn status(&self) -> String {
        providers::diagnostics::report(&self.diagnostics())
    }

    /// The facts that `tmploc status` and the diagnostics view show.
    fn diagnostics(&self) -> Vec<providers::diagnostics::Line> {
        use providers::diagnostics::Line;
        let st = self.state.borrow();
        let files = if !st.config.providers.files {
            Line::ok("files", "off")
        } else if st.indexing {
            Line::ok(
                "files",
                format!("{} entries (indexing)", st.file_index.entries.len()),
            )
        } else if st.file_index.truncated {
            Line::problem(
                "files",
                format!(
                    "{} entries, the limit is reached (increase files.max_entries)",
                    st.file_index.entries.len()
                ),
            )
        } else {
            Line::ok("files", format!("{} entries", st.file_index.entries.len()))
        };
        let config = match &st.config_error {
            Some(e) => Line::problem("config", format!("{e} (tmploc uses the defaults)")),
            None if paths::config_file().exists() => {
                Line::ok("config", paths::display(&paths::config_file()))
            }
            None => Line::ok("config", "defaults (no config file)"),
        };
        let hyprland = if !st.config.providers.windows {
            Line::ok("hyprland", "windows off")
        } else if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_none() {
            Line::ok("hyprland", "not running under Hyprland")
        } else {
            match crate::hyprland::clients() {
                Some(c) => Line::ok("hyprland", format!("connected, {} windows", c.len())),
                None => Line::problem("hyprland", "cannot read the windows from the socket"),
            }
        };
        let clipboard = match (st.config.clipboard.enabled, st.watcher.is_some()) {
            (false, _) => Line::ok("clipboard", "off"),
            (true, true) => Line::ok("clipboard", "on"),
            (true, false) => Line::problem("clipboard", "on, but wl-paste does not operate"),
        };
        let history = if st.storage.is_some() {
            Line::ok(
                "history",
                format!(
                    "{} items, {} favorites, {} past queries",
                    st.user.usage.len(),
                    st.user.favorites.len(),
                    st.queries.len()
                ),
            )
        } else {
            Line::problem(
                "history",
                format!(
                    "the database is not available ({})",
                    paths::display(&paths::database_file())
                ),
            )
        };
        let updates = if crate::update::managed_by_nomarchy() {
            Line::ok("updates", "nomarchy update")
        } else if crate::update::Source::from_config(&st.config.updates).is_none() {
            Line::ok("updates", "no release source")
        } else if let Some(release) = st.update.pending() {
            Line::ok("updates", format!("{} is available", release.version))
        } else if st.update.last_check == 0 {
            Line::ok("updates", "not checked")
        } else {
            let hours = (storage::now() - st.update.last_check) / 3600;
            Line::ok(
                "updates",
                format!(
                    "up to date (checked {hours}h ago{})",
                    if st.config.updates.check {
                        ""
                    } else {
                        ", automatic checks off"
                    }
                ),
            )
        };
        let log_size = std::fs::metadata(paths::log_file()).map_or(0, |m| m.len());
        let mut lines = vec![
            Line::ok("version", env!("CARGO_PKG_VERSION")),
            Line::ok("pid", std::process::id().to_string()),
            Line::ok("uptime", format!("{}s", self.started.elapsed().as_secs())),
            Line::ok("visible", self.w.window.is_visible().to_string()),
            if self.layer_shell {
                Line::ok("window", "layer shell")
            } else {
                Line::ok("window", "normal window")
            },
            Line::ok("theme", st.theme_source.to_string()),
            config,
            Line::ok("applications", st.catalog.apps.len().to_string()),
            Line::ok("quicklinks", st.catalog.quicklinks.len().to_string()),
            Line::ok("snippets", st.catalog.snippets.len().to_string()),
            Line::ok(
                "commands",
                format!(
                    "{} custom, {} system",
                    st.catalog.scripts.len(),
                    st.catalog.system.len()
                ),
            ),
            files,
            hyprland,
            clipboard,
            history,
            Line::ok(
                "timer",
                st.timer
                    .describe(storage::now())
                    .unwrap_or_else(|| "off".to_owned()),
            ),
            updates,
            Line::ok(
                "log",
                format!(
                    "{} ({} KiB)",
                    paths::display(&paths::log_file()),
                    log_size / 1024
                ),
            ),
        ];
        if st.config.extensions.enabled {
            let loaded = &st.catalog.extensions;
            if loaded.extensions.is_empty() && loaded.errors.is_empty() {
                lines.push(Line::ok("extensions", "none"));
            }
            for ext in &loaded.extensions {
                lines.push(Line::ok("extension", providers::extensions::describe(ext)));
            }
            for (folder, error) in &loaded.errors {
                lines.push(Line::problem("extension", format!("{folder}: {error}")));
            }
        } else {
            lines.push(Line::ok("extensions", "off"));
        }
        lines.extend(providers::diagnostics::tools(st.config.clipboard.enabled));
        lines
    }

    // ---- theme ----------------------------------------------------------

    fn apply_theme(&self) {
        let (palette, source) = theme::load_active();
        let tokens = {
            let st = self.state.borrow();
            theme::Tokens::from_palette(palette.as_ref(), &st.config.theme)
        };
        let css = format!("{}{}", tokens.css_definitions(), style::BASE_CSS);
        self.w.css.load_from_string(&css);
        tracing::info!("theme: {source}");
        let mut st = self.state.borrow_mut();
        st.theme_source = source;
        st.accent = tokens.accent.to_string();
    }

    fn watch_files(self: &Rc<Self>) {
        let mut monitors = Vec::new();
        for path in theme::watch_files() {
            if let Some(m) = self.monitor(&path, Self::schedule_theme_reload) {
                monitors.push(m);
            }
        }
        if let Some(m) = self.monitor(&paths::config_file(), Self::schedule_config_reload) {
            monitors.push(m);
        }
        self.state.borrow_mut().monitors = monitors;

        let this = Rc::clone(self);
        let app_monitor = gio::AppInfoMonitor::get();
        app_monitor.connect_changed(move |_| this.schedule_apps_reload());
        self.state.borrow_mut().app_monitor = Some(app_monitor);
    }

    fn monitor(
        self: &Rc<Self>,
        path: &std::path::Path,
        on_change: fn(&Rc<Self>),
    ) -> Option<gio::FileMonitor> {
        // A file monitor watches the name in its directory, so it also sees
        // atomic replacement (write to a temporary file, then rename).
        let file = gio::File::for_path(path);
        let monitor = file
            .monitor_file(gio::FileMonitorFlags::WATCH_MOVES, gio::Cancellable::NONE)
            .inspect_err(|e| tracing::debug!("cannot watch {}: {e}", path.display()))
            .ok()?;
        let this = Rc::clone(self);
        monitor.connect_changed(move |_, _, _, event| {
            if !matches!(event, gio::FileMonitorEvent::ChangesDoneHint) {
                on_change(&this);
            }
        });
        Some(monitor)
    }

    fn debounce(
        self: &Rc<Self>,
        slot: fn(&mut State) -> &mut Option<glib::SourceId>,
        delay: Duration,
        run: fn(&Rc<Self>),
    ) {
        if let Some(id) = slot(&mut self.state.borrow_mut()).take() {
            id.remove();
        }
        let this = Rc::clone(self);
        let id = glib::timeout_add_local_once(delay, move || {
            *slot(&mut this.state.borrow_mut()) = None;
            run(&this);
        });
        *slot(&mut self.state.borrow_mut()) = Some(id);
    }

    fn schedule_theme_reload(self: &Rc<Self>) {
        self.debounce(
            |s| &mut s.theme_timer,
            RELOAD_DELAY,
            |this| {
                this.apply_theme();
            },
        );
    }

    fn schedule_config_reload(self: &Rc<Self>) {
        self.debounce(
            |s| &mut s.config_timer,
            RELOAD_DELAY,
            |this| {
                tracing::info!("settings file changed");
                this.reload();
            },
        );
    }

    fn schedule_apps_reload(self: &Rc<Self>) {
        self.debounce(
            |s| &mut s.apps_timer,
            Duration::from_secs(1),
            |this| {
                let apps = {
                    let st = this.state.borrow();
                    if st.config.providers.applications {
                        let mut apps = providers::apps::discover();
                        providers::apps::apply_aliases(&mut apps, &st.config.aliases);
                        apps
                    } else {
                        Vec::new()
                    }
                };
                this.state.borrow_mut().catalog.apps = apps;
                if this.w.window.is_visible() {
                    this.refresh_results();
                }
            },
        );
    }

    // ---- files ----------------------------------------------------------

    fn rebuild_file_index(self: &Rc<Self>) {
        let config = {
            let mut st = self.state.borrow_mut();
            if !st.config.providers.files {
                st.file_index = Arc::new(files::Index::default());
                return;
            }
            if st.indexing {
                return;
            }
            st.indexing = true;
            st.config.files.clone()
        };
        let this = Rc::clone(self);
        glib::spawn_future_local(async move {
            let result = gio::spawn_blocking(move || files::build_index(&config)).await;
            let mut st = this.state.borrow_mut();
            st.indexing = false;
            match result {
                Ok(index) => {
                    st.file_index = Arc::new(index);
                    st.index_built = Some(Instant::now());
                }
                Err(_) => tracing::error!("the file index worker failed"),
            }
        });
    }

    fn schedule_file_search(self: &Rc<Self>, query: String, generation: u64) {
        if let Some(id) = self.state.borrow_mut().file_timer.take() {
            id.remove();
        }
        let this = Rc::clone(self);
        let id = glib::timeout_add_local_once(FILE_SEARCH_DELAY, move || {
            this.state.borrow_mut().file_timer = None;
            let index = Arc::clone(&this.state.borrow().file_index);
            let this2 = Rc::clone(&this);
            glib::spawn_future_local(async move {
                let hits =
                    gio::spawn_blocking(move || files::search(&index, &query, FILE_RESULTS)).await;
                if let Ok(hits) = hits {
                    this2.files_ready(generation, &hits);
                }
            });
        });
        self.state.borrow_mut().file_timer = Some(id);
    }

    fn schedule_extension_search(
        self: &Rc<Self>,
        ext: providers::extensions::Extension,
        query: String,
        generation: u64,
    ) {
        let this = Rc::clone(self);
        let delay = ext.provider.as_ref().map_or(EXTENSION_DELAY, |p| p.delay);
        let id = glib::timeout_add_local_once(delay, move || {
            this.state.borrow_mut().extension_timer = None;
            let this2 = Rc::clone(&this);
            glib::spawn_future_local(async move {
                let ext2 = ext.clone();
                let result =
                    gio::spawn_blocking(move || providers::extensions::run_provider(&ext2, &query))
                        .await
                        .unwrap_or_else(|_| Err("The extension stopped".into()))
                        .and_then(|out| providers::extensions::parse_response(&out, &ext));
                let items = result.unwrap_or_else(|e| {
                    tracing::warn!("extension {}: {e}", ext.name);
                    vec![providers::extensions::message_item(&ext, &e)]
                });
                this2.extension_ready(generation, &ext.title, items);
            });
        });
        self.state.borrow_mut().extension_timer = Some(id);
    }

    /// Shows the results of an extension in place of all other results.
    fn extension_ready(&self, generation: u64, title: &str, items: Vec<Item>) {
        {
            let mut st = self.state.borrow_mut();
            if st.generation != generation {
                return;
            }
            let section = crate::search::section_name(title);
            let user = st.user.clone();
            let found: Vec<Item> = items
                .into_iter()
                .map(|mut item| {
                    if item.section.is_empty() {
                        item.section = section;
                    }
                    crate::search::add_user_actions(&mut item, &user);
                    item
                })
                .collect();
            st.results = found;
        }
        self.render(0);
    }

    fn files_ready(&self, generation: u64, hits: &[files::Hit]) {
        let selected = self.selected_index();
        {
            let mut st = self.state.borrow_mut();
            if st.generation != generation || hits.is_empty() {
                return;
            }
            let max = st.config.launcher.max_results;
            let user = st.user.clone();
            let known: std::collections::HashSet<String> =
                st.results.iter().map(|i| i.id.clone()).collect();
            // The web search result stays the last result.
            let web = st
                .results
                .last()
                .is_some_and(|i| i.category == crate::search::Category::Web);
            let web = if web { st.results.pop() } else { None };
            for hit in hits {
                if st.results.len() >= max {
                    break;
                }
                let mut item = providers::file_item(&hit.path, hit.is_dir);
                item.section = "Files";
                if known.contains(&item.id) {
                    continue;
                }
                crate::search::add_user_actions(&mut item, &user);
                st.results.push(item);
            }
            st.results.extend(web);
        }
        // New rows go after the current ones, so the selection stays.
        self.render(selected.unwrap_or(0));
    }

    // ---- results --------------------------------------------------------

    fn set_query(&self, text: &str) {
        self.suppress_change.set(true);
        self.w.entry.set_text(text);
        self.suppress_change.set(false);
    }

    /// Switches the view, clears the query and shows the new results.
    fn set_view(self: &Rc<Self>, view: View) {
        self.state.borrow_mut().view = view;
        if view == View::Clipboard {
            self.load_clips();
        }
        if let Some(source) = self.state.borrow_mut().sys_source.take() {
            source.remove();
        }
        if view == View::System {
            self.start_system_sampling();
        }
        if view == View::Notes {
            self.state.borrow_mut().notes = providers::notes::load(&providers::notes::dir());
        }
        if view == View::Processes {
            self.state.borrow_mut().processes = providers::processes::list();
        }
        match view.label() {
            Some(label) => {
                self.w.view_label.set_text(label);
                self.w.view_label.set_visible(true);
                self.w.entry.set_primary_icon_name(None);
                self.w.entry.add_css_class("tmploc-search-in-view");
            }
            None => {
                self.w.view_label.set_visible(false);
                self.w.entry.remove_css_class("tmploc-search-in-view");
                self.w
                    .entry
                    .set_primary_icon_name(Some("system-search-symbolic"));
            }
        }
        self.w.entry.set_placeholder_text(Some(view.placeholder()));
        self.close_actions();
        self.set_query("");
        self.refresh_results();
        self.w.entry.grab_focus();
    }

    fn refresh_results(self: &Rc<Self>) {
        let query = self.w.entry.text().to_string();
        // Read before the state is borrowed: it borrows the state too.
        let diagnostics =
            (self.state.borrow().view == View::Diagnostics).then(|| self.diagnostics());
        let update_item = self.update_item();
        let timer_item = self.timer_item();
        let mut currency_item = self.currency_item(&query);
        let (generation, search_files, extension) = {
            let mut st = self.state.borrow_mut();
            st.generation += 1;
            st.armed = None;
            let view = st.view;
            let mut results = match view {
                View::Main if query.trim().is_empty() => {
                    let mut items: Vec<Item> = timer_item.into_iter().chain(update_item).collect();
                    items.extend(st.catalog.empty_view(&st.config, &st.user));
                    items
                }
                View::Main => {
                    let mut items = st.catalog.search(&query, &st.config, &st.user);
                    if let Some(item) = currency_item.take() {
                        items.insert(0, item);
                    }
                    items
                }
                View::Emoji => providers::emoji::search(&query, &st.user, EMOJI_RESULTS),
                View::Snippets => providers::snippets::search(&query, &st.catalog.snippets),
                View::Settings => providers::settings::items(&query, &st.config),
                View::Notes => providers::notes::search(&query, &st.notes, storage::now()),
                View::System => providers::sysinfo::items(&query, &st.sys_lines),
                View::Diagnostics => providers::diagnostics::items(
                    &query,
                    diagnostics.as_deref().unwrap_or_default(),
                    paths::log_file(),
                ),
                View::Processes => {
                    providers::processes::search(&query, &st.processes, PROCESS_RESULTS)
                }
                View::Clipboard => providers::clipboard::search(
                    &query,
                    &st.clips,
                    st.config.clipboard.enabled,
                    storage::now(),
                ),
            };
            if view == View::Main {
                results.truncate(st.config.launcher.max_results);
                if st.config.providers.web
                    && let Some(item) = providers::web::item(&query, &st.config.web_search.engine)
                {
                    results.push(item);
                }
            }
            st.results = results;
            let extension = if view == View::Main {
                providers::extensions::match_provider(&st.catalog.extensions.extensions, &query)
                    .map(|(ext, rest)| (ext.clone(), rest))
            } else {
                None
            };
            // A keyword query is only for its extension. Keep the results of the
            // extension from the last query until the new results come, so that
            // the list does not flash while the user types.
            if let Some((ext, _)) = &extension {
                let own = format!("ext:{}:", ext.name);
                st.results.retain(|item| item.id.starts_with(&own));
            }
            let search_files = view == View::Main
                && extension.is_none()
                && st.config.providers.files
                && query.trim().chars().count() >= st.config.search.file_min_chars;
            (st.generation, search_files, extension)
        };
        {
            let mut st = self.state.borrow_mut();
            if let Some(id) = st.file_timer.take() {
                id.remove();
            }
            if let Some(id) = st.extension_timer.take() {
                id.remove();
            }
        }
        self.render(0);
        if search_files {
            self.schedule_file_search(query.trim().to_owned(), generation);
        }
        if let Some((ext, rest)) = extension {
            self.schedule_extension_search(ext, rest, generation);
        }
    }

    fn render(&self, select: usize) {
        let list = &self.w.list;
        list.remove_all();
        let st = self.state.borrow();
        let query = crate::search::rank::Query::new(&self.w.entry.text());
        for item in &st.results {
            let armed = st.armed.as_deref() == Some(item.id.as_str());
            let highlight = if item.category.is_answer() {
                Vec::new()
            } else {
                query.indices(&item.title)
            };
            list.append(&build_row(item, armed, &highlight, &st.accent));
        }
        let count = st.results.len();
        drop(st);
        if count > 0 {
            self.select(select.min(count - 1));
        } else {
            self.update_footer();
        }
    }

    fn selected_index(&self) -> Option<usize> {
        self.w
            .list
            .selected_row()
            .and_then(|r| usize::try_from(r.index()).ok())
    }

    fn select(&self, index: usize) {
        if let Some(row) = self.w.list.row_at_index(index as i32) {
            self.w.list.select_row(Some(&row));
            scroll_into_view(&self.w.scroll, &self.w.list, &row);
        }
        self.update_footer();
    }

    fn move_selection(&self, delta: i32) {
        let count = self.state.borrow().results.len() as i32;
        if count == 0 {
            return;
        }
        let current = self.selected_index().map_or(-1, |i| i as i32);
        let next = if current < 0 {
            0
        } else if delta.abs() == 1 {
            (current + delta).rem_euclid(count)
        } else {
            (current + delta).clamp(0, count - 1)
        };
        self.select(next as usize);
    }

    fn selected_item(&self) -> Option<Item> {
        let index = self.selected_index()?;
        self.state.borrow().results.get(index).cloned()
    }

    /// The result count is in the search row. The footer shows only
    /// messages, for example an error or "Copied".
    fn update_footer(&self) {
        let st = self.state.borrow();
        let status = &self.w.status;
        status.remove_css_class("tmploc-status-error");
        status.remove_css_class("tmploc-status-ok");
        if let Some((text, is_error)) = &st.message {
            status.set_text(text);
            status.add_css_class(if *is_error {
                "tmploc-status-error"
            } else {
                "tmploc-status-ok"
            });
            self.w.footer.set_visible(true);
        } else {
            self.w.footer.set_visible(false);
        }
        if self.w.entry.text().trim().is_empty() {
            self.w.count.set_text("");
        } else {
            let n = st.results.len();
            self.w
                .count
                .set_text(&format!("{n} result{}", if n == 1 { "" } else { "s" }));
        }
    }

    fn set_message(&self, text: impl Into<String>, is_error: bool) {
        self.state.borrow_mut().message = Some((text.into(), is_error));
        self.update_footer();
    }

    // ---- actions --------------------------------------------------------

    fn activate_selected(self: &Rc<Self>) {
        let Some(item) = self.selected_item() else {
            return;
        };
        let Some(primary) = item.primary() else {
            return;
        };
        if let Some(confirm) = item.confirm.as_ref().or(primary.confirm.as_ref()) {
            let armed = self.state.borrow().armed.as_deref() == Some(item.id.as_str());
            if !armed {
                let index = self.selected_index().unwrap_or(0);
                self.state.borrow_mut().armed = Some(item.id.clone());
                self.render(index);
                self.set_message(confirm.clone(), false);
                return;
            }
        }
        self.state.borrow_mut().armed = None;
        self.run_action(&item, 0);
    }

    /// Runs a secondary action. An action with a confirmation needs a
    /// second Enter on the same action.
    fn confirm_then_run(self: &Rc<Self>, item: &Item, index: usize) {
        let Some(action) = item.actions.get(index) else {
            return;
        };
        if let Some(confirm) = &action.confirm {
            let key = format!("{}#{index}", item.id);
            let armed = self.state.borrow().armed.as_deref() == Some(key.as_str());
            if !armed {
                self.state.borrow_mut().armed = Some(key);
                self.set_message(confirm.clone(), false);
                return;
            }
        }
        self.state.borrow_mut().armed = None;
        self.run_action(item, index);
    }

    fn run_action(self: &Rc<Self>, item: &Item, index: usize) {
        let Some(action) = item.actions.get(index) else {
            return;
        };
        let result: Result<AfterAction, String> = match &action.kind {
            ActionKind::LaunchApp(info) => actions::launch_app(info).map(|()| AfterAction::Hide),
            ActionKind::LaunchAppAction(info, action) => {
                actions::launch_app_action(info, action);
                Ok(AfterAction::Hide)
            }
            ActionKind::OpenUri(uri) => actions::open_uri(uri).map(|()| AfterAction::Hide),
            ActionKind::OpenPath(path) => actions::open_path(path).map(|()| AfterAction::Hide),
            ActionKind::RevealPath(path) => actions::reveal_path(path).map(|()| AfterAction::Hide),
            ActionKind::Copy(text) => {
                actions::copy_text(text);
                Ok(AfterAction::Hide)
            }
            ActionKind::Builtin(builtin) => self.run_builtin(*builtin),
            ActionKind::OpenView(view) => {
                self.set_view(*view);
                Ok(AfterAction::Stay)
            }
            ActionKind::Forget(id) => {
                self.forget(id);
                Ok(AfterAction::Refresh)
            }
            ActionKind::AddFavorite(id) => self
                .with_storage(|s| s.add_favorite(id))
                .map(|()| AfterAction::Refresh),
            ActionKind::RemoveFavorite(id) => self
                .with_storage(|s| s.remove_favorite(id))
                .map(|()| AfterAction::Refresh),
            ActionKind::CopySnippet(text) => glib::DateTime::now_local()
                .map_err(|e| format!("Could not read the time: {e}"))
                .map(|now| {
                    actions::copy_text(&providers::snippets::expand(text, &now));
                    AfterAction::Hide
                }),
            ActionKind::RunScript(run) => actions::run_script(run).map(|()| AfterAction::Hide),
            ActionKind::AddNote(text) => {
                let stamp = glib::DateTime::now_local()
                    .and_then(|t| t.format("%Y%m%d-%H%M%S"))
                    .map_or_else(|_| storage::now().to_string(), |s| s.to_string());
                providers::notes::add(&providers::notes::dir(), text, &stamp).map(|_| {
                    if self.state.borrow().view == View::Notes {
                        self.state.borrow_mut().notes =
                            providers::notes::load(&providers::notes::dir());
                    }
                    self.set_query("");
                    self.refresh_results();
                    self.set_message("Note saved", false);
                    AfterAction::Stay
                })
            }
            ActionKind::DeleteNote(path) => providers::notes::delete(path).map(|()| {
                self.state.borrow_mut().notes = providers::notes::load(&providers::notes::dir());
                AfterAction::Refresh
            }),
            ActionKind::SetSetting(key, literal) => {
                providers::settings::write(&paths::config_file(), key, literal.as_deref()).map(
                    |()| {
                        self.reload();
                        AfterAction::Select(self.selected_index().unwrap_or(0))
                    },
                )
            }
            ActionKind::Signal(pid, signal) => {
                providers::processes::send(*pid, *signal).map(|()| {
                    // Read the list again; the process can take a moment to stop.
                    let this = Rc::clone(self);
                    glib::timeout_add_local_once(
                        std::time::Duration::from_millis(300),
                        move || {
                            if this.state.borrow().view == View::Processes {
                                this.state.borrow_mut().processes = providers::processes::list();
                                let selected = this.selected_index().unwrap_or(0);
                                this.refresh_results();
                                this.select(selected.min(this.result_count().saturating_sub(1)));
                            }
                        },
                    );
                    AfterAction::Stay
                })
            }
            ActionKind::Window(op) => {
                // Hide first, so that the launcher does not keep the
                // keyboard focus from the window.
                self.hide();
                let op = op.clone();
                glib::idle_add_local_once(move || {
                    if let Err(e) = crate::hyprland::run(&op) {
                        tracing::warn!("{e}");
                        actions::notify("tmploc", &e, true);
                    }
                });
                Ok(AfterAction::Hide)
            }
            ActionKind::SetQuery(text) => {
                self.close_actions();
                self.w.entry.set_text(text);
                self.w.entry.set_position(-1);
                return;
            }
            ActionKind::DeleteClip(text) => {
                let result = self.with_storage(|s| s.delete_clip(text));
                self.load_clips();
                result.map(|()| AfterAction::Refresh)
            }
            ActionKind::MoveFavorite(id, delta) => {
                let selected = self.selected_index().unwrap_or(0) as i64;
                self.with_storage(|s| s.move_favorite(id, *delta))
                    .map(|()| AfterAction::Select((selected + delta).max(0) as usize))
            }
        };
        let bookkeeping = matches!(
            action.kind,
            ActionKind::Forget(_)
                | ActionKind::AddFavorite(_)
                | ActionKind::RemoveFavorite(_)
                | ActionKind::MoveFavorite(..)
                | ActionKind::DeleteClip(_)
        );
        match result {
            Ok(after) => {
                if !bookkeeping {
                    if item.track_usage {
                        self.record_use(&item.id);
                    }
                    self.record_query(item);
                }
                match after {
                    AfterAction::Hide => self.hide(),
                    AfterAction::Refresh => {
                        let selected = self.selected_index().unwrap_or(0);
                        self.reload_user_data();
                        self.close_actions();
                        self.refresh_results();
                        self.select(selected.min(self.result_count().saturating_sub(1)));
                    }
                    AfterAction::Select(index) => {
                        self.reload_user_data();
                        self.close_actions();
                        self.refresh_results();
                        self.select(index.min(self.result_count().saturating_sub(1)));
                    }
                    AfterAction::Stay => self.close_actions(),
                }
            }
            Err(error) => {
                tracing::warn!("{error}");
                self.close_actions();
                self.set_message(error, true);
            }
        }
    }

    fn run_builtin(self: &Rc<Self>, builtin: Builtin) -> Result<AfterAction, String> {
        match builtin {
            Builtin::OpenSettings => {
                let path = paths::config_file();
                if !path.exists() {
                    std::fs::create_dir_all(paths::config_dir())
                        .and_then(|()| std::fs::write(&path, config::TEMPLATE))
                        .map_err(|e| format!("Could not create {}: {e}", paths::display(&path)))?;
                }
                actions::open_path(&path)?;
                Ok(AfterAction::Hide)
            }
            Builtin::Reload => {
                self.reload();
                let error = self.state.borrow().config_error.clone();
                match error {
                    Some(e) => Err(format!("Settings error: {e}")),
                    None => {
                        self.set_query("");
                        self.refresh_results();
                        self.set_message("Reloaded", false);
                        Ok(AfterAction::Stay)
                    }
                }
            }
            Builtin::RebuildFileIndex => {
                self.state.borrow_mut().index_built = None;
                self.rebuild_file_index();
                self.set_message("Rebuilding the file index", false);
                Ok(AfterAction::Stay)
            }
            Builtin::ClearHistory => {
                {
                    let mut st = self.state.borrow_mut();
                    if let Some(storage) = &st.storage {
                        storage
                            .clear()
                            .and_then(|()| storage.clear_queries())
                            .map_err(|e| format!("Could not clear the history: {e}"))?;
                    }
                    st.user.usage.clear();
                    st.queries.clear();
                    st.query_pos = None;
                }
                self.set_query("");
                self.refresh_results();
                self.set_message("Usage history cleared", false);
                Ok(AfterAction::Stay)
            }
            Builtin::ClearClipboard => {
                self.with_storage(Storage::clear_clips)?;
                self.state.borrow_mut().clips.clear();
                self.set_query("");
                self.refresh_results();
                self.set_message("Clipboard history cleared", false);
                Ok(AfterAction::Stay)
            }
            Builtin::StartFocus | Builtin::StartBreak => {
                use crate::pomodoro::{Phase, Timer};
                let (phase, minutes, notify) = {
                    let p = &self.state.borrow().config.pomodoro;
                    if builtin == Builtin::StartFocus {
                        (Phase::Focus, p.focus_minutes, p.notify)
                    } else {
                        (Phase::Break, p.break_minutes, p.notify)
                    }
                };
                self.set_timer(Timer::start(phase, minutes, storage::now()));
                if notify {
                    actions::notify(
                        &format!("{} started", phase.label()),
                        &format!("{minutes} minutes"),
                        false,
                    );
                }
                Ok(AfterAction::Hide)
            }
            Builtin::PauseTimer | Builtin::ResumeTimer | Builtin::StopTimer => {
                use crate::pomodoro::Timer;
                let timer = self.state.borrow().timer;
                if timer == Timer::Idle {
                    return Err("No timer runs".into());
                }
                let now = storage::now();
                self.set_timer(match builtin {
                    Builtin::PauseTimer => timer.pause(now),
                    Builtin::ResumeTimer => timer.resume(now),
                    _ => Timer::Idle,
                });
                Ok(AfterAction::Refresh)
            }
            Builtin::FormatJson | Builtin::MinifyJson => {
                let text = providers::devtools::read_clipboard()?;
                let json =
                    providers::devtools::reformat_json(&text, builtin == Builtin::FormatJson)?;
                actions::copy_text(&json);
                self.set_message(
                    if builtin == Builtin::FormatJson {
                        "The JSON on the clipboard is formatted"
                    } else {
                        "The JSON on the clipboard is minified"
                    },
                    false,
                );
                Ok(AfterAction::Stay)
            }
            Builtin::PickColor => {
                if paths::find_program("hyprpicker").is_none() {
                    return Err(
                        "Pick Color needs hyprpicker. Install the hyprpicker package".into(),
                    );
                }
                let this = Rc::clone(self);
                glib::spawn_future_local(async move {
                    // Wait until the launcher is hidden, so that it is not
                    // in the picture.
                    glib::timeout_future(std::time::Duration::from_millis(150)).await;
                    let result = gio::spawn_blocking(providers::color::pick)
                        .await
                        .unwrap_or_else(|_| Err("The color picker stopped".into()));
                    match result {
                        Ok(Some(hex)) => {
                            this.show();
                            this.w.entry.set_text(&hex);
                            this.w.entry.set_position(-1);
                        }
                        Ok(None) => {}
                        Err(e) => actions::notify("tmploc", &e, true),
                    }
                });
                Ok(AfterAction::Hide)
            }
            Builtin::CheckUpdate if crate::update::managed_by_nomarchy() => {
                let run = providers::scripts::Run {
                    title: "Update Nomarchy".into(),
                    argv: crate::update::nomarchy_command(),
                    cwd: paths::expand_tilde("~"),
                    terminal: true,
                    output: crate::config::ScriptOutput::None,
                };
                actions::run_script(&run)?;
                Ok(AfterAction::Hide)
            }
            Builtin::CheckUpdate => {
                self.check_for_update(true);
                Ok(AfterAction::Stay)
            }
            Builtin::InstallUpdate => self.install_update(),
            Builtin::SkipUpdate => {
                {
                    let mut st = self.state.borrow_mut();
                    st.update.skipped = st.update.pending().map(|r| r.version.clone());
                    st.update.save();
                }
                Ok(AfterAction::Refresh)
            }
            Builtin::Quit => {
                let app = self.app.clone();
                glib::idle_add_local_once(move || app.quit());
                Ok(AfterAction::Hide)
            }
        }
    }

    fn record_use(&self, id: &str) {
        let mut st = self.state.borrow_mut();
        let now = storage::now();
        if let Some(storage) = &st.storage
            && let Err(e) = storage.record_use(id, now)
        {
            tracing::warn!("could not save usage: {e}");
        }
        let entry = st.user.usage.entry(id.to_owned()).or_insert(Usage {
            count: 0,
            last_used: now,
        });
        entry.count += 1;
        entry.last_used = now;
    }

    fn forget(&self, id: &str) {
        let mut st = self.state.borrow_mut();
        if let Some(storage) = &st.storage
            && let Err(e) = storage.forget(id)
        {
            tracing::warn!("could not update the history: {e}");
        }
        st.user.usage.remove(id);
    }

    fn with_storage(&self, f: impl FnOnce(&Storage) -> rusqlite::Result<()>) -> Result<(), String> {
        let st = self.state.borrow();
        let storage = st
            .storage
            .as_ref()
            .ok_or_else(|| "The database is not available".to_owned())?;
        f(storage).map_err(|e| format!("Could not save: {e}"))
    }

    fn reload_user_data(&self) {
        let mut st = self.state.borrow_mut();
        if let Some(user) = st.storage.as_ref().and_then(|s| s.user_data().ok()) {
            st.user = user;
        }
    }

    fn result_count(&self) -> usize {
        self.state.borrow().results.len()
    }

    /// Saves the current query in the query history. Queries that led to
    /// a sensitive item (for example a clipboard entry) are not saved.
    fn record_query(&self, item: &Item) {
        let query = self.w.entry.text().trim().to_owned();
        let mut st = self.state.borrow_mut();
        if query.is_empty()
            || !st.config.search.query_history
            || item.sensitive
            || st.view != View::Main
        {
            return;
        }
        if let Some(storage) = &st.storage
            && let Err(e) = storage.record_query(&query, storage::now())
        {
            tracing::warn!("could not save the query: {e}");
        }
        st.queries.retain(|q| *q != query);
        st.queries.insert(0, query);
        st.queries.truncate(storage::MAX_QUERIES);
    }

    /// Steps through the query history: `-1` is older, `1` is newer.
    fn step_query_history(self: &Rc<Self>, delta: i32) {
        let next = {
            let st = self.state.borrow();
            if st.queries.is_empty() {
                return;
            }
            match (st.query_pos, delta) {
                (None, d) if d < 0 => Some(0),
                (Some(p), d) if d < 0 => Some((p + 1).min(st.queries.len() - 1)),
                (None | Some(0), _) => None,
                (Some(p), _) => Some(p - 1),
            }
        };
        let text = {
            let mut st = self.state.borrow_mut();
            st.query_pos = next;
            next.map_or_else(String::new, |p| st.queries[p].clone())
        };
        self.suppress_change.set(true);
        self.w.entry.set_text(&text);
        self.w.entry.set_position(-1);
        self.suppress_change.set(false);
        self.refresh_results();
    }

    // ---- action panel ---------------------------------------------------

    fn actions_open(&self) -> bool {
        self.w.actions_panel.is_visible()
    }

    fn open_actions(&self) {
        let Some(item) = self.selected_item() else {
            return;
        };
        if item.actions.is_empty() {
            return;
        }
        let list = &self.w.actions_list;
        list.remove_all();
        for (i, action) in item.actions.iter().enumerate() {
            let row_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 16);
            let label = gtk4::Label::new(Some(&action.label));
            label.set_xalign(0.0);
            label.set_hexpand(true);
            row_box.append(&label);
            let key = if i == 0 { Some("↵") } else { action.shortcut };
            if let Some(key) = key {
                row_box.append(&key_cap(key));
            }
            let row = gtk4::ListBoxRow::new();
            row.set_child(Some(&row_box));
            list.append(&row);
        }
        if let Some(first) = list.row_at_index(0) {
            list.select_row(Some(&first));
        }
        self.w.actions_panel.set_visible(true);
    }

    fn close_actions(&self) {
        self.w.actions_panel.set_visible(false);
    }

    fn move_action_selection(&self, delta: i32) {
        let list = &self.w.actions_list;
        let count = self.selected_item().map_or(0, |i| i.actions.len()) as i32;
        if count == 0 {
            return;
        }
        let current = list.selected_row().map_or(0, |r| r.index());
        let next = (current + delta).rem_euclid(count);
        if let Some(row) = list.row_at_index(next) {
            list.select_row(Some(&row));
        }
    }

    fn activate_selected_action(self: &Rc<Self>) {
        let Some(item) = self.selected_item() else {
            return;
        };
        let index = self
            .w
            .actions_list
            .selected_row()
            .map_or(0, |r| r.index().max(0) as usize);
        if index == 0 {
            self.close_actions();
            self.activate_selected();
        } else {
            self.confirm_then_run(&item, index);
        }
    }

    /// Runs the action of the selected item that has `shortcut`.
    fn run_shortcut(self: &Rc<Self>, shortcut: &str) -> bool {
        let Some(item) = self.selected_item() else {
            return false;
        };
        let Some(index) = item
            .actions
            .iter()
            .position(|a| a.shortcut == Some(shortcut))
        else {
            return false;
        };
        self.confirm_then_run(&item, index);
        true
    }

    // ---- signals and keys -----------------------------------------------

    fn connect_signals(self: &Rc<Self>) {
        let this = Rc::clone(self);
        self.w.entry.connect_changed(move |_| {
            if this.suppress_change.get() {
                return;
            }
            {
                let mut st = this.state.borrow_mut();
                st.message = None;
                st.query_pos = None;
            }
            this.close_actions();
            this.refresh_results();
        });

        let this = Rc::clone(self);
        self.w.list.connect_row_activated(move |_, row| {
            this.select(row.index().max(0) as usize);
            this.activate_selected();
        });

        let this = Rc::clone(self);
        self.w.actions_list.connect_row_activated(move |list, row| {
            list.select_row(Some(row));
            this.activate_selected_action();
        });

        let keys = gtk4::EventControllerKey::new();
        keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
        let this = Rc::clone(self);
        keys.connect_key_pressed(move |_, key, _, modifiers| this.on_key(key, modifiers));
        self.w.window.add_controller(keys);

        // A normal window can be closed by the window manager; keep the
        // daemon and the window object.
        self.w.window.connect_close_request(|window| {
            window.set_visible(false);
            glib::Propagation::Stop
        });
    }

    fn on_key(self: &Rc<Self>, key: gdk::Key, modifiers: gdk::ModifierType) -> glib::Propagation {
        use gdk::Key;
        let ctrl = modifiers.contains(gdk::ModifierType::CONTROL_MASK);
        let shift = modifiers.contains(gdk::ModifierType::SHIFT_MASK);
        if ctrl && shift {
            let shortcut = match key {
                Key::f | Key::F => Some("Ctrl+Shift+F"),
                Key::Up => Some("Ctrl+Shift+Up"),
                Key::Down => Some("Ctrl+Shift+Down"),
                _ => None,
            };
            if let Some(shortcut) = shortcut {
                self.close_actions();
                self.run_shortcut(shortcut);
                return glib::Propagation::Stop;
            }
        }
        if ctrl && matches!(key, Key::o | Key::O) && self.run_shortcut("Ctrl+O") {
            self.close_actions();
            return glib::Propagation::Stop;
        }
        if ctrl && matches!(key, Key::Delete | Key::KP_Delete) {
            self.close_actions();
            self.run_shortcut("Ctrl+Delete");
            return glib::Propagation::Stop;
        }
        if ctrl && matches!(key, Key::Up | Key::Down) {
            self.close_actions();
            self.step_query_history(if key == Key::Up { -1 } else { 1 });
            return glib::Propagation::Stop;
        }
        let panel = self.actions_open();
        let handled = match key {
            Key::Escape => {
                if panel {
                    self.close_actions();
                } else if self.state.borrow().view == View::Main {
                    self.hide();
                } else {
                    self.set_view(View::Main);
                }
                true
            }
            Key::BackSpace
                if !panel
                    && self.w.entry.text().is_empty()
                    && self.state.borrow().view != View::Main =>
            {
                self.set_view(View::Main);
                true
            }
            Key::Up | Key::KP_Up => {
                self.move_any(panel, -1);
                true
            }
            Key::Down | Key::KP_Down => {
                self.move_any(panel, 1);
                true
            }
            Key::p | Key::P if ctrl => {
                self.move_any(panel, -1);
                true
            }
            Key::n | Key::N if ctrl => {
                self.move_any(panel, 1);
                true
            }
            Key::Page_Up => {
                self.move_selection(-6);
                true
            }
            Key::Page_Down => {
                self.move_selection(6);
                true
            }
            Key::Return | Key::KP_Enter | Key::ISO_Enter if ctrl && !panel => {
                self.run_shortcut("Ctrl+Enter");
                true
            }
            Key::Return | Key::KP_Enter | Key::ISO_Enter => {
                if panel {
                    self.activate_selected_action();
                } else {
                    self.activate_selected();
                }
                true
            }
            Key::k | Key::K if ctrl => {
                if panel {
                    self.close_actions();
                } else {
                    self.open_actions();
                }
                true
            }
            Key::Tab if !panel => {
                self.open_actions();
                true
            }
            Key::ISO_Left_Tab if panel => {
                self.close_actions();
                true
            }
            Key::Tab | Key::ISO_Left_Tab => true,
            Key::c | Key::C if ctrl && !self.entry_has_selection() => self.run_shortcut("Ctrl+C"),
            _ => false,
        };
        if handled {
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    }

    fn move_any(&self, panel: bool, delta: i32) {
        if panel {
            self.move_action_selection(delta);
        } else {
            self.move_selection(delta);
        }
    }

    fn entry_has_selection(&self) -> bool {
        self.w.entry.selection_bounds().is_some()
    }

    // ---- placement ------------------------------------------------------

    fn place_on_focused_monitor(&self) {
        let window = &self.w.window;
        let monitor = find_focused_monitor();
        let geometry = monitor
            .as_ref()
            .map(gdk::prelude::MonitorExt::geometry)
            .or_else(|| {
                gdk::Display::default()
                    .and_then(|d| d.monitors().item(0))
                    .and_downcast::<gdk::Monitor>()
                    .map(|m| m.geometry())
            });

        let st = self.state.borrow();
        let launcher = &st.config.launcher;
        let (width, height) = match geometry {
            Some(g) => fit_size(launcher.width, launcher.height, g.width(), g.height()),
            None => (launcher.width, launcher.height),
        };
        self.w.root.set_size_request(width, height);

        if self.layer_shell {
            window.set_monitor(monitor.as_ref());
            match (launcher.top_offset, geometry) {
                (Some(offset), Some(g)) => {
                    let top = ((f64::from(g.height()) * offset) as i32 - style::SHADOW_MARGIN)
                        .clamp(0, (g.height() - height - 2 * style::SHADOW_MARGIN).max(0));
                    window.set_anchor(Edge::Top, true);
                    window.set_margin(Edge::Top, top);
                }
                _ => {
                    window.set_anchor(Edge::Top, false);
                    window.set_margin(Edge::Top, 0);
                }
            }
        }
    }
}

enum AfterAction {
    Hide,
    /// Read the user data again and keep the selection.
    Refresh,
    /// Read the user data again and select this row.
    Select(usize),
    Stay,
}

/// The launcher size for a monitor: the configured size, made smaller to
/// fit with a border of free space on small screens.
pub fn fit_size(width: i32, height: i32, monitor_w: i32, monitor_h: i32) -> (i32, i32) {
    let max_w = (monitor_w - 48 - 2 * style::SHADOW_MARGIN).max(240);
    let max_h = (monitor_h * 7 / 10 - 2 * style::SHADOW_MARGIN).max(180);
    (width.min(max_w), height.min(max_h))
}

fn find_focused_monitor() -> Option<gdk::Monitor> {
    let name = hyprland::focused_monitor()?;
    let display = gdk::Display::default()?;
    let monitors = display.monitors();
    (0..monitors.n_items())
        .filter_map(|i| monitors.item(i).and_downcast::<gdk::Monitor>())
        .find(|m| m.connector().as_deref() == Some(name.as_str()))
}

fn scroll_into_view(scroll: &gtk4::ScrolledWindow, list: &gtk4::ListBox, row: &gtk4::ListBoxRow) {
    let Some(bounds) = row.compute_bounds(list) else {
        return;
    };
    let adj = scroll.vadjustment();
    let top = f64::from(bounds.y());
    let bottom = top + f64::from(bounds.height());
    let padding = 6.0;
    if top - padding < adj.value() {
        adj.set_value((top - padding).max(0.0));
    } else if bottom + padding > adj.value() + adj.page_size() {
        adj.set_value(bottom + padding - adj.page_size());
    }
}

fn key_cap(text: &str) -> gtk4::Label {
    let label = gtk4::Label::new(Some(text));
    label.add_css_class("tmploc-key");
    label
}

/// Pango markup for `text` with the characters at `highlight` in the
/// accent color.
fn highlight_markup(text: &str, highlight: &[usize], accent: &str) -> String {
    let mut markup = String::new();
    let mut open = false;
    for (i, c) in text.chars().enumerate() {
        let hit = highlight.binary_search(&i).is_ok();
        if hit && !open {
            markup.push_str("<span foreground=\"");
            markup.push_str(accent);
            markup.push_str("\">");
            open = true;
        } else if !hit && open {
            markup.push_str("</span>");
            open = false;
        }
        markup.push_str(&glib::markup_escape_text(&c.to_string()));
    }
    if open {
        markup.push_str("</span>");
    }
    markup
}

fn icon_widget(icon: &Icon) -> gtk4::Widget {
    if let Icon::Color(r, g, b) = *icon {
        let swatch = gtk4::DrawingArea::new();
        swatch.set_content_width(28);
        swatch.set_content_height(28);
        swatch.set_valign(gtk4::Align::Center);
        swatch.set_draw_func(move |_, cr, w, h| {
            let (w, h) = (f64::from(w), f64::from(h));
            let radius = 7.0;
            cr.new_sub_path();
            cr.arc(
                w - radius,
                radius,
                radius,
                -std::f64::consts::FRAC_PI_2,
                0.0,
            );
            cr.arc(
                w - radius,
                h - radius,
                radius,
                0.0,
                std::f64::consts::FRAC_PI_2,
            );
            cr.arc(
                radius,
                h - radius,
                radius,
                std::f64::consts::FRAC_PI_2,
                std::f64::consts::PI,
            );
            cr.arc(
                radius,
                radius,
                radius,
                std::f64::consts::PI,
                1.5 * std::f64::consts::PI,
            );
            cr.close_path();
            cr.set_source_rgb(
                f64::from(r) / 255.0,
                f64::from(g) / 255.0,
                f64::from(b) / 255.0,
            );
            let _ = cr.fill_preserve();
            // A thin outline, so that colors near the background show.
            cr.set_source_rgba(0.5, 0.5, 0.5, 0.45);
            cr.set_line_width(1.0);
            let _ = cr.stroke();
        });
        return swatch.upcast();
    }
    if let Icon::Text(text) = icon {
        let label = gtk4::Label::new(Some(text));
        label.add_css_class("tmploc-glyph");
        label.set_size_request(28, 28);
        return label.upcast();
    }
    icon_image(icon).upcast()
}

fn icon_image(icon: &Icon) -> gtk4::Image {
    const FALLBACK: &str = "application-x-executable";
    let theme = gdk::Display::default().map(|d| gtk4::IconTheme::for_display(&d));
    let image = match (icon, theme) {
        (Icon::Gio(gicon), Some(theme)) if !theme.has_gicon(gicon) => {
            // A file icon (gio::FileIcon) is not in the theme but is valid.
            if gicon.is::<gio::FileIcon>() {
                gtk4::Image::from_gicon(gicon)
            } else {
                gtk4::Image::from_icon_name(FALLBACK)
            }
        }
        (Icon::Gio(gicon), _) => gtk4::Image::from_gicon(gicon),
        (Icon::Named(name), Some(theme)) if !theme.has_icon(name) => {
            gtk4::Image::from_icon_name(FALLBACK)
        }
        (Icon::Named(name), _) => gtk4::Image::from_icon_name(name),
        (Icon::Text(_) | Icon::Color(..), _) => gtk4::Image::from_icon_name(FALLBACK),
    };
    image.set_pixel_size(28);
    image
}

fn build_row(item: &Item, armed: bool, highlight: &[usize], accent: &str) -> gtk4::ListBoxRow {
    let row_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);

    let image = icon_widget(&item.icon);
    row_box.append(&image);

    let text = gtk4::Box::new(gtk4::Orientation::Vertical, 1);
    text.set_hexpand(true);
    text.set_valign(gtk4::Align::Center);

    let title = gtk4::Label::new(None);
    if highlight.is_empty() || accent.is_empty() {
        title.set_text(&item.title);
    } else {
        title.set_markup(&highlight_markup(&item.title, highlight, accent));
    }
    title.set_xalign(0.0);
    title.set_ellipsize(pango::EllipsizeMode::End);
    title.add_css_class("tmploc-title");
    if item.category.is_answer() {
        title.add_css_class(if item.actions.is_empty() {
            "tmploc-calc-error"
        } else {
            "tmploc-calc-result"
        });
        title.set_selectable(false);
    }
    text.append(&title);

    let subtitle_text = if armed {
        item.confirm
            .clone()
            .or_else(|| item.primary().and_then(|a| a.confirm.clone()))
            .unwrap_or_default()
    } else {
        item.subtitle.clone()
    };
    if !subtitle_text.is_empty() {
        let subtitle = gtk4::Label::new(Some(&subtitle_text));
        subtitle.set_xalign(0.0);
        subtitle.set_ellipsize(pango::EllipsizeMode::Middle);
        subtitle.add_css_class("tmploc-subtitle");
        if armed {
            subtitle.add_css_class("tmploc-confirm");
        }
        text.append(&subtitle);
    }
    row_box.append(&text);

    let row = gtk4::ListBoxRow::new();
    row.set_child(Some(&row_box));
    row.set_focusable(false);
    // The header function reads the section from the widget name.
    row.set_widget_name(item.section);
    row
}

fn section_header(row: &gtk4::ListBoxRow, before: Option<&gtk4::ListBoxRow>) {
    let section = row.widget_name();
    let same = before.is_some_and(|b| b.widget_name() == section);
    if section.is_empty() || same {
        row.set_header(None::<&gtk4::Widget>);
        return;
    }
    let label = gtk4::Label::new(Some(&section));
    label.set_xalign(0.0);
    label.add_css_class("tmploc-section");
    if before.is_none() {
        label.add_css_class("tmploc-section-first");
    }
    row.set_header(Some(&label));
}

fn build_widgets(app: &gtk4::Application, layer_shell: bool) -> Widgets {
    let window = gtk4::ApplicationWindow::builder()
        .application(app)
        .title("tmploc")
        .decorated(false)
        .resizable(false)
        .build();
    window.add_css_class("tmploc-window");

    if layer_shell {
        window.init_layer_shell();
        window.set_layer(Layer::Overlay);
        window.set_namespace(Some(LAYER_NAMESPACE));
        window.set_keyboard_mode(KeyboardMode::Exclusive);
        window.set_exclusive_zone(-1);
        tracing::info!("using layer shell");
    } else {
        tracing::warn!("using a normal window (layer shell is off or not supported)");
    }

    let css = gtk4::CssProvider::new();
    if let Some(display) = gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &css,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }

    let entry = gtk4::Entry::new();
    entry.set_placeholder_text(Some("Search applications, files, commands…"));
    entry.set_primary_icon_name(Some("system-search-symbolic"));
    entry.set_has_frame(false);
    entry.add_css_class("tmploc-search");

    let view_label = gtk4::Label::new(None);
    view_label.add_css_class("tmploc-view");
    view_label.set_valign(gtk4::Align::Center);
    view_label.set_visible(false);
    let search_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    search_row.append(&view_label);
    search_row.append(&entry);
    entry.set_hexpand(true);
    let count = gtk4::Label::new(None);
    count.add_css_class("tmploc-count");
    count.set_valign(gtk4::Align::Center);
    search_row.append(&count);

    let divider = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    divider.add_css_class("tmploc-divider");

    let list = gtk4::ListBox::new();
    list.add_css_class("tmploc-results");
    list.set_selection_mode(gtk4::SelectionMode::Single);
    list.set_activate_on_single_click(true);
    list.set_focusable(false);
    let empty = gtk4::Label::new(Some("No results"));
    empty.add_css_class("tmploc-empty");
    list.set_placeholder(Some(&empty));
    list.set_header_func(section_header);

    let scroll = gtk4::ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .vexpand(true)
        .child(&list)
        .build();
    scroll.add_css_class("tmploc-scroll");
    scroll.set_focusable(false);

    let status = gtk4::Label::new(None);
    status.set_xalign(0.0);
    status.set_hexpand(true);
    status.set_ellipsize(pango::EllipsizeMode::End);

    let footer = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    footer.add_css_class("tmploc-footer");
    footer.append(&status);
    footer.set_visible(false);

    let column = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    column.append(&search_row);
    column.append(&divider);
    column.append(&scroll);
    column.append(&footer);

    let actions_title = gtk4::Label::new(Some("Actions"));
    actions_title.set_xalign(0.0);
    actions_title.add_css_class("tmploc-actions-title");
    let actions_list = gtk4::ListBox::new();
    actions_list.set_selection_mode(gtk4::SelectionMode::Single);
    actions_list.set_focusable(false);
    let actions_panel = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    actions_panel.add_css_class("tmploc-actions");
    actions_panel.set_halign(gtk4::Align::End);
    actions_panel.set_valign(gtk4::Align::End);
    actions_panel.set_width_request(260);
    actions_panel.append(&actions_title);
    actions_panel.append(&actions_list);
    actions_panel.set_visible(false);

    let root = gtk4::Overlay::new();
    root.add_css_class("tmploc-root");
    root.set_child(Some(&column));
    root.add_overlay(&actions_panel);
    root.set_overflow(gtk4::Overflow::Hidden);
    root.set_margin_top(style::SHADOW_MARGIN);
    root.set_margin_bottom(style::SHADOW_MARGIN);
    root.set_margin_start(style::SHADOW_MARGIN);
    root.set_margin_end(style::SHADOW_MARGIN);
    root.set_size_request(680, 440);

    window.set_child(Some(&root));

    Widgets {
        window,
        root,
        entry,
        view_label,
        list,
        scroll,
        status,
        footer,
        count,
        actions_panel,
        actions_list,
        css,
    }
}

#[cfg(test)]
mod tests {
    use super::{fit_size, highlight_markup};

    #[test]
    fn markup_wraps_runs_and_escapes() {
        assert_eq!(
            highlight_markup("a<bc", &[1, 2, 3], "#fff"),
            "a<span foreground=\"#fff\">&lt;bc</span>"
        );
        assert_eq!(
            highlight_markup("abcd", &[0, 2], "#fff"),
            "<span foreground=\"#fff\">a</span>b<span foreground=\"#fff\">c</span>d"
        );
    }

    #[test]
    fn size_fits_small_screens() {
        assert_eq!(fit_size(680, 440, 1280, 832), (680, 440));
        let (w, h) = fit_size(680, 440, 640, 480);
        assert!(w <= 640 - 48 && h <= 480);
        assert_eq!(fit_size(680, 440, 100, 100), (240, 180));
    }
}
