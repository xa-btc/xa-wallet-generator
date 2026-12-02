#![cfg_attr(windows, windows_subsystem = "windows")]
mod engine;
mod index;
mod studio;
use eframe::egui::{self, Color32, RichText};
use engine::{Engine, Settings};
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
fn string(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or_default().into()
}
fn number(v: &Value, k: &str) -> u64 {
    v[k].as_u64().unwrap_or(0)
}
fn fmt(n: u64) -> String {
    let s = n.to_string();
    let mut r = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            r.push(',')
        }
        r.push(c)
    }
    r
}
fn opts(v: &[(&str, &str)]) -> Vec<(String, String)> {
    v.iter().map(|&(a, b)| (a.into(), b.into())).collect()
}
fn pairs(v: &Value) -> Vec<(String, String)> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| Some((a[0].as_str()?.into(), a[1].as_str()?.into())))
        .collect()
}
fn checks(ui: &mut egui::Ui, chosen: &mut Vec<String>, options: &[(String, String)]) {
    ui.horizontal_wrapped(|ui| {
        for (id, label) in options {
            let mut on = chosen.contains(id);
            if ui.checkbox(&mut on, label).changed() {
                if on {
                    chosen.push(id.clone())
                } else {
                    chosen.retain(|v| v != id)
                }
            }
        }
    });
}
struct App {
    view: studio::Studio,
    s: Settings,
    settings_path: PathBuf,
    eng: Option<Engine>,
    cat: Value,
    tab: usize,
    busy: bool,
    prepared: bool,
    load_fraction: f32,
    manual_load: bool,
    start_when_ready: bool,
    loaded_slot: Option<(usize, String, bool)>,
    status: String,
    notice: String,
    odds: f64,
    attempts: u64,
    kept: u64,
    rare: u64,
    rate: f64,
    last: Option<(Instant, u64)>,
    saved: Value,
    filters: Value,
    detail: Option<Value>,
    delete: Option<(String, bool)>,
    batches: Value,
    totals: Value,
    close_when_done: bool,
    online: bool,
}
impl App {
    fn new(cc: &eframe::CreationContext<'_>, root: &Path, archive: &Path) -> Self {
        if let Some(font_dir) = std::env::var_os("WINDIR") {
            let mut fonts = egui::FontDefinitions::default();
            if let Ok(bytes) = std::fs::read(Path::new(&font_dir).join("Fonts/seguisym.ttf")) {
                fonts.font_data.insert(
                    "Windows symbols".into(),
                    egui::FontData::from_owned(bytes).into(),
                );
                for family in fonts.families.values_mut() {
                    family.push("Windows symbols".into());
                }
                let mut bold = fonts.families[&egui::FontFamily::Proportional].clone();
                if let Ok(bytes) = std::fs::read(Path::new(&font_dir).join("Fonts/segoeuib.ttf")) {
                    fonts.font_data.insert(
                        "Segoe UI Bold".into(),
                        egui::FontData::from_owned(bytes).into(),
                    );
                    bold.insert(0, "Segoe UI Bold".into());
                }
                fonts
                    .families
                    .insert(egui::FontFamily::Name("Header".into()), bold);
                cc.egui_ctx.set_fonts(fonts);
            }
        }
        let mut vis = egui::Visuals::dark();
        vis.panel_fill = Color32::from_rgb(19, 24, 32);
        vis.window_fill = vis.panel_fill;
        vis.selection.bg_fill = Color32::from_rgb(39, 82, 124);
        cc.egui_ctx.set_visuals(vis);
        cc.egui_ctx.style_mut(|s| {
            s.spacing.item_spacing = egui::vec2(9., 8.);
            s.spacing.button_padding = egui::vec2(12., 5.);
        });
        let path = root.join("native-settings.json");
        let engine = Engine::open(&root.join("wallet-runtime"), archive);
        let status = engine
            .as_ref()
            .err()
            .map(|e| format!("Could not start the local engine: {e}"))
            .unwrap_or("Detecting processors…".into());
        let settings = Settings::load(&path);
        let view = studio::Studio::new(&settings);
        let saved_filters = view.saved_defaults(&settings);
        Self {
            view,
            s: settings,
            settings_path: path,
            eng: engine.ok(),
            cat: Value::Null,
            tab: 0,
            busy: false,
            prepared: false,
            load_fraction: 0.,
            manual_load: false,
            start_when_ready: false,
            loaded_slot: None,
            status,
            notice: String::new(),
            odds: 0.,
            attempts: 0,
            kept: 0,
            rare: 0,
            rate: 0.,
            last: None,
            saved: Value::Null,
            filters: saved_filters,
            detail: None,
            delete: None,
            batches: Value::Null,
            totals: Value::Null,
            close_when_done: false,
            online: false,
        }
    }
    fn command(&mut self, msg: Value) {
        if let Some(e) = &self.eng {
            if let Err(err) = e.send(msg) {
                self.notice = err.to_string()
            }
        }
    }
    fn refresh(&mut self) {
        self.command(json!({"type":"list","filters":self.filters}));
        self.command(json!({"type":"batches"}));
        self.command(json!({"type":"totals"}));
    }
    fn events(&mut self) {
        while let Some(v) = self.eng.as_ref().and_then(|e| e.events.try_recv().ok()) {
            match v["type"].as_str().unwrap_or("") {
                "catalog" => {
                    self.cat = v;
                    self.online = true;
                    self.status = "Ready".into();
                    self.command(json!({"type":"totals"}));
                }
                "load" => {
                    if let Some(e) = self.eng.as_mut() {
                        e.load(v["cached"] == true);
                    }
                }
                "reading" => {
                    let (bytes, total) = (number(&v, "bytes"), number(&v, "total"));
                    self.load_fraction = bytes as f32 / total.max(1) as f32;
                    self.status = format!(
                        "Reading {} · {:.1} / {:.1} MB ({:.0}%)",
                        string(&v, "file"),
                        bytes as f64 / 1e6,
                        total as f64 / 1e6,
                        100. * self.load_fraction
                    );
                }
                "finalizing" => {
                    self.load_fraction = 1.;
                    self.status = string(&v, "stage");
                }
                "loaded" => {
                    self.busy = false;
                    self.view.eligible = number(&v, "eligible");
                    self.loaded_slot =
                        Some((self.s.slot, self.s.chain.clone(), self.s.processor == "cpu"));
                    self.status = format!(
                        "List ready · {} eligible targets · {} skipped",
                        fmt(self.view.eligible),
                        fmt(number(&v, "skipped"))
                    );
                    self.manual_load = false;
                    if self.start_when_ready && !self.close_when_done {
                        self.start(false);
                    }
                }
                "preview" if !self.busy => {
                    self.odds = v["odds"]["probability"].as_f64().unwrap_or(0.);
                    self.view.eligible = number(&v["odds"], "eligible");
                }
                "started" => {
                    self.view.eligible = number(&v, "eligible");
                    self.view.hunt_hits = 0;
                    self.prepared = true;
                    self.odds = v["odds"]["probability"].as_f64().unwrap_or(0.);
                    self.status = format!(
                        "Hunting · {} eligible words · {} skipped",
                        fmt(number(&v, "eligible")),
                        fmt(number(&v, "skipped"))
                    );
                    if let Some(x) = v["examples"].as_array() {
                        if !x.is_empty() {
                            self.notice = format!(
                                "Skipped: {}",
                                x.iter()
                                    .filter_map(Value::as_str)
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            );
                        }
                    }
                }
                "session" => {
                    if v["group"] == self.view.group {
                        self.view.data = v;
                    }
                }
                "progress" => {
                    self.view.elapsed = number(&v, "elapsed");
                    self.view.checked = number(&v, "sessionAttempts");
                    self.view.revision = number(&v, "revision");
                    self.attempts = number(&v, "attempts");
                    self.kept = number(&v, "kept");
                    self.view.hunt_hits = self.kept;
                    self.rare = number(&v, "rareCount");
                    let now = Instant::now();
                    match self.last {
                        Some((t, n)) if t.elapsed().as_secs_f64() >= 1. => {
                            self.rate = (self.attempts.saturating_sub(n)) as f64
                                / t.elapsed().as_secs_f64();
                            self.last = Some((now, self.attempts));
                        }
                        None => self.last = Some((now, self.attempts)),
                        _ => {}
                    }
                }
                "done" => {
                    self.busy = false;
                    self.status = string(&v, "message");
                    if v["error"] == true {
                        self.notice = self.status.clone();
                    }
                    self.session_query();
                    self.command(json!({"type":"totals"}));
                    if self.tab == 1 {
                        self.refresh();
                    }
                }
                "offline" => {
                    self.busy = false;
                    self.online = false;
                    self.status = string(&v, "message");
                }
                "notice" => self.notice = string(&v, "message"),
                "list" => self.saved = v,
                "batches" => self.batches = v["rows"].clone(),
                "totals" => self.totals = v,
                "reveal" => {
                    self.view.revealed = false;
                    self.detail = Some(v["wallet"].clone());
                }
                "refresh" => self.refresh(),
                _ => {}
            }
        }
    }
    fn start(&mut self, preload: bool) {
        if let Some(message) = studio::typed_error(&self.s) {
            self.notice = message;
            return;
        }
        if let Err(e) = self.s.save(&self.settings_path) {
            self.notice = format!("Settings save failed: {e}");
            return;
        }
        if let Some(engine) = self.eng.as_mut() {
            match engine.begin(&self.s, preload) {
                Ok(()) => {
                    self.busy = true;
                    self.manual_load = preload;
                    self.start_when_ready = false;
                    self.prepared = false;
                    self.load_fraction = 0.;
                    self.loaded_slot = None;
                    self.notice.clear();
                    self.status = if preload {
                        "Preparing word list…"
                    } else {
                        "Preparing hunt…"
                    }
                    .into();
                    self.attempts = 0;
                    self.kept = 0;
                    self.rare = 0;
                    self.rate = 0.;
                    self.last = None;
                }
                Err(e) => self.notice = e.to_string(),
            }
        }
    }
}
fn rank(ui: &mut egui::Ui, id: &str, v: &mut u32, cat: &Value) {
    let mut opts = cat["ranks"].as_array().cloned().unwrap_or_default();
    if let Some(first) = opts.first_mut() {
        *first = json!("Any rarity");
    }
    egui::ComboBox::from_id_salt(id)
        .width(ui.available_width())
        .truncate()
        .selected_text(
            opts.get(*v as usize)
                .and_then(Value::as_str)
                .unwrap_or("Any rarity"),
        )
        .show_ui(ui, |ui| {
            for (i, r) in opts.iter().enumerate() {
                ui.selectable_value(v, i as u32, r.as_str().unwrap_or(""));
            }
        });
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.events();
        ctx.request_repaint_after(Duration::from_millis(150));
        if ctx.input(|i| i.viewport().close_requested()) && self.busy {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if !self.close_when_done {
                self.close_when_done = true;
                if let Some(e) = &mut self.eng {
                    e.stop();
                }
                self.status = "Stopping and saving before exit…".into();
            }
        }
        if self.close_when_done && !self.busy {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        self.studio(ctx);
        if let Some((id, batch)) = self.delete.clone() {
            let confirmation = egui::Modal::new("confirm-deletion".into()).show(ctx, |ui| {
                ui.set_width(360.);
                ui.heading(if batch {
                    "Delete imported batch?"
                } else {
                    "Delete saved wallet?"
                });
                if batch {
                    if let Some(row) = self
                        .batches
                        .as_array()
                        .and_then(|rows| rows.iter().find(|b| b["id"] == id))
                    {
                        ui.strong(string(row, "filename"));
                    }
                    ui.label("Wallets found only in this batch will be removed.");
                } else {
                    ui.monospace(&id);
                }
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        self.delete = None;
                    }
                    if ui.button("Delete").clicked() {
                        self.command(json!({"type":"delete","id":id,"batch":batch}));
                        self.delete = None;
                        self.detail = None;
                    }
                });
            });
            if confirmation.should_close() {
                self.delete = None;
            }
        }
    }
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        let _ = self.s.save(&self.settings_path);
    }
}
fn main() -> eframe::Result {
    let exe = std::env::current_exe().expect("Executable path");
    let root = exe.parent().unwrap().to_path_buf();
    if std::env::args().nth(1).as_deref() == Some("--verify-runtime") {
        std::process::exit(smoke(&root));
    }
    let archive = root.join("saved");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1360., 850.])
            .with_min_inner_size([710., 550.]),
        ..Default::default()
    };
    eframe::run_native(
        "XA Wallet Generator",
        options,
        Box::new(move |cc| Ok(Box::new(App::new(cc, &root, &archive)))),
    )
}
fn smoke(root: &Path) -> i32 {
    let result = (|| -> Result<(), Box<dyn std::error::Error>> {
        let work = std::env::args_os()
            .nth(2)
            .map(PathBuf::from)
            .ok_or("A new temporary verification directory is required")?;
        std::fs::create_dir(&work)?;
        let archive = work.join("saved");
        let mut e = Engine::open(&root.join("wallet-runtime"), &archive)?;
        let mut s = Settings {
            processor: std::env::args().nth(3).unwrap_or_else(|| "all".into()),
            chain: std::env::args().nth(4).unwrap_or_else(|| "btc".into()),
            ..Settings::default()
        };
        if let Some(file) = std::env::args_os().nth(5) {
            s.lists[0].files.push(file.into());
        } else {
            s.lists[0].text = match s.chain.as_str() {
                "btc" => "bc1q44",
                "eth" => "0x0000000000000000000000000000000000001234, 0x0000000000000000000000000000000000005678\nFa",
                _ => "Wo",
            }
            .into();
        }
        let mut found = 0;
        let mut attempts = 0;
        let mut count = 0;
        let mut devices = 0;
        let mut stopped = false;
        let mut preloaded = false;
        let mut progress_events = 0;
        let deadline = Instant::now() + Duration::from_secs(360);
        loop {
            if Instant::now() > deadline {
                return Err("Verification deadline reached".into());
            }
            let v = e.events.recv_timeout(Duration::from_secs(120))?;
            match v["type"].as_str().unwrap_or("") {
                "catalog" => e.begin(&s, true)?,
                "loaded" => {
                    preloaded = true;
                    e.begin(&s, false)?;
                }
                "reading" => {
                    progress_events += 1;
                }
                "load" => {
                    if preloaded && v["cached"] != true {
                        return Err("Preloaded list was not reused".into());
                    }
                    e.load(v["cached"] == true);
                }
                "started" => {
                    if !preloaded || (!s.lists[0].files.is_empty() && progress_events == 0) {
                        return Err("List preparation did not finish before generation".into());
                    }
                    count = number(&v, "eligible");
                    if s.chain == "eth" && s.lists[0].files.is_empty() && count != 3 {
                        return Err("Expected all three typed Ethereum targets to load".into());
                    }
                    devices = number(&v, "devices");
                }
                "progress" => {
                    attempts = number(&v, "attempts");
                    found = number(&v, "kept");
                    if found > 0 && !stopped {
                        e.stop();
                        stopped = true;
                    }
                }
                "done" => {
                    if v["error"] == true {
                        return Err(string(&v, "message").into());
                    }
                    e.send(json!({"type":"list","filters":{"pageSize":1}}))?;
                }
                "list" => {
                    if number(&v, "total") != found || found == 0 {
                        return Err("Archive count mismatch".into());
                    }
                    let w = &v["wallets"][0];
                    if !w["hits"].as_array().is_some_and(|h| {
                        h.iter().any(|x| {
                            w["address"]
                                .as_str()
                                .unwrap_or("")
                                .contains(x.as_str().unwrap_or("-"))
                        })
                    }) {
                        return Err("Invalid exact hit".into());
                    }
                    break;
                }
                "notice" | "offline" => return Err(string(&v, "message").into()),
                _ => {}
            }
        }
        std::fs::write(
            work.join("result.json"),
            json!({"attempts":attempts,"matches":found,"eligible":count,"gpu_devices":devices})
                .to_string(),
        )?;
        Ok(())
    })();
    if let Err(e) = result {
        eprintln!("{e}");
        1
    } else {
        0
    }
}
