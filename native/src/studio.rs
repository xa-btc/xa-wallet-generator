use super::*;
use egui::{text::LayoutJob, Align, FontId, Frame, Layout, Margin, Stroke, TextFormat, Vec2};
pub(super) struct Studio {
    pub group: String,
    pub data: Value,
    pub revision: u64,
    pub elapsed: u64,
    pub checked: u64,
    pub eligible: u64,
    pub hunt_hits: u64,
    pub revealed: bool,
    pub result: Value,
    last_query: Instant,
    last_totals: Instant,
    preview: Value,
    last_preview: Instant,
    guide: bool,
    confirm_clear: Option<String>,
    word_search: [String; 2],
    word_order: [String; 2],
    zone_len: u32,
    theme: Option<bool>,
    settings_open: bool,
    compact: bool,
}
const POS: &[(&str, &str)] = &[
    ("all", "✓ All positions"),
    ("first", "Starts with"),
    ("last", "Ends with"),
    ("middle", "Middle"),
    ("caps", "CAPS"),
    ("proper", "Proper"),
    ("lowercase", "lower"),
    ("scattered", "sCaTter"),
    ("replacement", "r2Pl4c3"),
];
const SORT: &[(&str, &str)] = &[
    ("score", "Highest rarity first"),
    ("repeat", "Longest repeat first"),
    ("matches", "Most matches first"),
    ("word", "Longest word first"),
    ("az", "Word matches A–Z"),
    ("new", "Newest first"),
];
const NAMES: [&str; 7] = [
    "Common",
    "Rare",
    "Ultra",
    "Epic",
    "Legendary",
    "Mythic",
    "Godlike",
];
const COLORS: [Color32; 7] = [
    Color32::GRAY,
    Color32::LIGHT_BLUE,
    Color32::from_rgb(156, 170, 255),
    Color32::from_rgb(224, 151, 255),
    Color32::from_rgb(255, 180, 81),
    Color32::from_rgb(255, 106, 135),
    Color32::GOLD,
];
fn defaults(saved: bool) -> Value {
    json!({"page":0,"pageSize":40,"query":"","sort":if saved{"new"}else{"score"},"chain":"all","kind":"all","category":"all","position":"all","minRank":0,"minRepeat":3,"exactText":false,"matchWord":"","includeWords":"false","showWords":true,"showRepeated":true})
}
fn restored(v: &Value, saved: bool) -> Value {
    let mut out = defaults(saved);
    if let Some(map) = v.as_object() {
        for (k, v) in map {
            if out.get(k).is_some() {
                out[k] = v.clone();
            }
        }
    }
    out["page"] = json!(0);
    out
}
impl Studio {
    pub fn new(s: &Settings) -> Self {
        Self {
            group: "search".into(),
            data: Value::Null,
            revision: 0,
            elapsed: 0,
            checked: 0,
            eligible: 0,
            hunt_hits: 0,
            revealed: false,
            result: restored(&s.result_filters, false),
            last_query: Instant::now(),
            last_totals: Instant::now(),
            preview: Value::Null,
            last_preview: Instant::now(),
            guide: false,
            confirm_clear: None,
            word_search: Default::default(),
            word_order: ["az".into(), "az".into()],
            zone_len: 6,
            theme: None,
            settings_open: true,
            compact: false,
        }
    }
    pub fn saved_defaults(&self, s: &Settings) -> Value {
        restored(&s.saved_filters, true)
    }
}
fn color(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}
fn accent(ui: &egui::Ui) -> Color32 {
    ui.visuals().hyperlink_color
}
fn bold(ui: &egui::Ui, size: f32) -> FontId {
    FontId::new(
        size,
        if ui.fonts(|f| {
            f.families()
                .contains(&egui::FontFamily::Name("Header".into()))
        }) {
            egui::FontFamily::Name("Header".into())
        } else {
            egui::FontFamily::Proportional
        },
    )
}
fn label(ui: &mut egui::Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .font(bold(ui, 10.))
            .color(ui.visuals().weak_text_color()),
    );
}
fn panel(ui: &egui::Ui) -> Frame {
    Frame::new()
        .fill(ui.visuals().window_fill)
        .stroke(ui.visuals().window_stroke)
        .corner_radius(8)
        .inner_margin(Margin::same(11))
}
fn inset(ui: &mut egui::Ui, draw: impl FnOnce(&mut egui::Ui)) {
    Frame::new()
        .fill(ui.visuals().extreme_bg_color)
        .stroke(ui.visuals().window_stroke)
        .corner_radius(6)
        .inner_margin(Margin::same(11))
        .show(ui, |u| {
            u.set_width(u.available_width());
            draw(u);
        });
}
fn section(ui: &mut egui::Ui, title: &str, open: bool, draw: impl FnOnce(&mut egui::Ui)) -> bool {
    let response = egui::CollapsingHeader::new(RichText::new(title).strong())
        .default_open(open)
        .show(ui, draw);
    response.body_response.is_some()
}
fn sidebar_section(ui: &mut egui::Ui, title: &str, draw: impl FnOnce(&mut egui::Ui)) {
    let id = ui.make_persistent_id(title);
    let mut state =
        egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false);
    let (rect, button) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 27.), egui::Sense::click());
    button.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), title)
    });
    ui.painter().text(
        rect.left_center(),
        egui::Align2::LEFT_CENTER,
        title,
        FontId::proportional(13.),
        ui.visuals().text_color(),
    );
    ui.painter().text(
        button.rect.right_center() - Vec2::new(4., 0.),
        egui::Align2::RIGHT_CENTER,
        if state.is_open() { "−" } else { "+" },
        FontId::proportional(12.),
        ui.visuals().weak_text_color(),
    );
    if button.clicked() {
        state.toggle(ui);
    }
    state.show_body_unindented(ui, draw);
}
fn select(ui: &mut egui::Ui, id: &str, val: &mut String, items: &[(String, String)]) {
    egui::ComboBox::from_id_salt(id)
        .width(ui.available_width().clamp(60., 420.))
        .truncate()
        .selected_text(
            items
                .iter()
                .find(|(k, _)| k == val)
                .map(|p| p.1.as_str())
                .unwrap_or(val),
        )
        .show_ui(ui, |ui| {
            for (k, l) in items {
                ui.selectable_value(val, k.clone(), l);
            }
        })
        .response
        .on_hover_text(
            items
                .iter()
                .find(|(k, _)| k == val)
                .map_or(val.as_str(), |p| p.1.as_str()),
        );
}
fn field(ui: &mut egui::Ui, title: &str, draw: impl FnOnce(&mut egui::Ui)) {
    ui.vertical(|ui| {
        label(ui, title);
        draw(ui);
    });
}
fn chip(ui: &mut egui::Ui, selected: bool, title: impl Into<egui::WidgetText>) -> egui::Response {
    let fill = if selected {
        ui.visuals().selection.bg_fill
    } else {
        ui.visuals().extreme_bg_color
    };
    let stroke = if selected {
        ui.visuals().selection.stroke
    } else {
        ui.visuals().window_stroke
    };
    ui.add(
        egui::Button::new(title)
            .fill(fill)
            .stroke(stroke)
            .corner_radius(5),
    )
}
fn valid_character(chain: &str, ch: char, separator: bool) -> bool {
    separator
        || match chain {
            "sol" => "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz".contains(ch),
            "btc" => "qpzry9x8gf2tvdw0s3jn54khce6mua7l".contains(ch.to_ascii_lowercase()),
            "eth" => ch.is_ascii_hexdigit(),
            _ => false,
        }
}
fn checked_chars<'a>(
    text: &'a str,
    chain: &'a str,
    list: bool,
) -> impl Iterator<Item = (char, bool)> + 'a {
    let start = text.len() - text.trim_start().len();
    let end = text.trim_end().len();
    text.char_indices().map(move |(i, ch)| {
        let separator = if list {
            ch.is_whitespace() || ch == ','
        } else {
            i < start || i >= end
        };
        (ch, valid_character(chain, ch, separator))
    })
}
fn network_edit(
    ui: &mut egui::Ui,
    value: &mut String,
    chain: &str,
    hint: &str,
    list: bool,
    multiline: bool,
) {
    let mut paint = |ui: &egui::Ui, text: &str, width: f32| {
        let mut job = LayoutJob::default();
        job.wrap.max_width = width;
        for (ch, valid) in checked_chars(text, chain, list) {
            let format = TextFormat {
                font_id: egui::TextStyle::Body.resolve(ui.style()),
                color: if valid {
                    ui.visuals().text_color()
                } else {
                    Color32::LIGHT_RED
                },
                ..Default::default()
            };
            job.append(ch.encode_utf8(&mut [0; 4]), 0., format);
        }
        ui.fonts(|fonts| fonts.layout_job(job))
    };
    let edit = if multiline {
        egui::TextEdit::multiline(value).desired_rows(2)
    } else {
        egui::TextEdit::singleline(value)
    };
    ui.add(
        edit.margin(Margin::symmetric(7, 6))
            .desired_width(f32::INFINITY)
            .hint_text(hint)
            .layouter(&mut paint),
    );
}
pub(super) fn typed_error(settings: &Settings) -> Option<String> {
    if settings.mode != "filtered" {
        return None;
    }
    let overflow = settings.overflow > 0;
    let custom = settings
        .direct
        .split(|c: char| c.is_whitespace() || c == ',')
        .all(str::is_empty)
        || (overflow && settings.overflow_source == "library");
    for (label, value, list, enabled) in [
        ("Starts with", &settings.prefix, false, true),
        ("Ends with", &settings.suffix, false, true),
        ("Direct words", &settings.direct, true, true),
        ("Custom words", &settings.custom, true, custom),
        (
            "Overflow words",
            &settings.overflow_words,
            true,
            overflow && settings.overflow_source == "custom",
        ),
    ] {
        if enabled {
            if let Some((ch, _)) =
                checked_chars(value, &settings.chain, list).find(|(_, valid)| !valid)
            {
                return Some(format!(
                    "{label} contains {ch:?}, which is outside the {} address alphabet.",
                    settings.chain.to_uppercase()
                ));
            }
        }
    }
    None
}
fn chips(ui: &mut egui::Ui, key: &mut String, items: &[(String, String)]) {
    ui.horizontal_wrapped(|ui| {
        for (k, l) in items {
            if chip(ui, key == k, l).clicked() {
                key.clone_from(k);
            }
        }
    });
}
fn pill(ui: &mut egui::Ui, text: &str) {
    Frame::new()
        .fill(ui.visuals().widgets.inactive.bg_fill)
        .corner_radius(4)
        .inner_margin(Margin::symmetric(5, 2))
        .show(ui, |ui| {
            ui.small(text);
        });
}
fn theme(ctx: &egui::Context, forest: bool) {
    let c = |a, b| color(if forest { b } else { a });
    let mut v = egui::Visuals::dark();
    v.panel_fill = c(0x060914, 0x0d100e);
    v.window_fill = c(0x101829, 0x141914);
    v.extreme_bg_color = c(0x080e1c, 0x10150e);
    v.window_stroke = Stroke::new(1.0_f32, c(0x2c3d5e, 0x344130));
    v.hyperlink_color = c(0x8bdcff, 0xc5f58a);
    v.override_text_color = Some(c(0xdfeaff, 0xe7eae3));
    v.selection.bg_fill = c(0x29446a, 0x38502c);
    v.selection.stroke = Stroke::new(1.0_f32, v.hyperlink_color);
    for w in [
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
    ] {
        w.corner_radius = 4.into();
        w.bg_stroke = Stroke::new(1.0_f32, c(0x344867, 0x405137));
        w.bg_fill = c(0x151e33, 0x222a1e);
        w.weak_bg_fill = w.bg_fill;
    }
    v.widgets.hovered.bg_fill = c(0x253655, 0x384831);
    v.widgets.hovered.weak_bg_fill = v.widgets.hovered.bg_fill;
    v.widgets.noninteractive.bg_stroke = v.window_stroke;
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = Vec2::new(6., 5.);
        s.spacing.interact_size.y = 24.;
        s.spacing.button_padding = Vec2::new(7., 4.);
        s.spacing.combo_width = 86.;
        s.spacing.text_edit_width = 105.;
    });
}
impl App {
    pub(super) fn session_query(&mut self) {
        self.view.last_query = Instant::now();
        self.command(json!({"type":"session","group":self.view.group,"filters":self.view.result}));
    }
    fn apply_preset(&mut self, id: &str) {
        if id == "reset" {
            let old = self.s.clone();
            self.s = Settings {
                chain: old.chain,
                generation: old.generation,
                processor: old.processor,
                workers: old.workers,
                gpu_workload: old.gpu_workload,
                lists: old.lists,
                slot: old.slot,
                forest: old.forest,
                mode: "filtered".into(),
                ..Settings::default()
            };
            self.view.result = defaults(false);
            self.session_query();
            return;
        }
        self.s.mode = "filtered".into();
        let repeat = id == "repeat" || id == "suffix-repeat";
        self.s.scope = match id {
            "ends" => "ends",
            "suffix" | "suffix-repeat" => "suffix",
            _ if id.starts_with("tier") => &self.s.scope,
            _ => "any",
        }
        .into();
        self.s.rank = id
            .strip_prefix("tier")
            .and_then(|s| s.parse().ok())
            .unwrap_or(if id == "ends" {
                1
            } else if id == "suffix" {
                2
            } else {
                3
            });
        self.s.repeat = if repeat { 6 } else { 0 };
        self.s.min_length = if repeat || id.starts_with("tier") {
            3
        } else if id == "ends" {
            4
        } else {
            5
        };
        self.s.library = !repeat;
        self.s.only = true;
        self.s.prefix.clear();
        self.s.suffix.clear();
        self.s.direct.clear();
        if repeat {
            self.s.ignore_repeats = false;
            self.s.custom.clear();
        }
        self.view.result = defaults(false);
        self.view.result["showWords"] = json!(!repeat);
        if repeat {
            self.view.result["sort"] = json!("repeat");
        }
        self.session_query();
    }
    fn zone(&mut self, ui: &mut egui::Ui) {
        let scope = &self.s.scope;
        let mut pos = if scope == "any" {
            "any"
        } else if scope.starts_with("first") {
            "front"
        } else if ["ends", "both", "joined"].contains(&scope.as_str()) {
            "split"
        } else {
            "last"
        }
        .to_string();
        let current = pos.clone();
        if pos == "front" || pos == "last" {
            self.view.zone_len = scope
                .trim_start_matches("first")
                .trim_start_matches("last")
                .parse()
                .unwrap_or(6);
        }
        for row in [
            [("front", "Front"), ("last", "Last")],
            [("any", "Anywhere"), ("split", "Split ends")],
        ] {
            ui.columns(2, |cols| {
                for (col, (id, name)) in cols.iter_mut().zip(row) {
                    let on = pos == id;
                    let tint = if on {
                        accent(col)
                    } else {
                        col.visuals().text_color()
                    };
                    let button = egui::Button::new(RichText::new(name).size(11.).color(if on {
                        color(0x101829)
                    } else {
                        tint
                    }))
                    .fill(if on {
                        tint
                    } else {
                        col.visuals().widgets.inactive.bg_fill
                    });
                    if col
                        .add_sized([col.available_width(), 25.], button)
                        .clicked()
                    {
                        pos = id.into();
                    }
                }
            });
        }
        match pos.as_str() {
            "any" => {
                self.s.scope = "any".into();
                label(ui, "MIN. WORD LENGTH");
                ui.add(egui::DragValue::new(&mut self.s.min_length).range(2..=10));
            }
            "split" => {
                if current != "split" {
                    self.s.scope = "ends".into();
                }
                select(
                    ui,
                    "split",
                    &mut self.s.scope,
                    &opts(&[
                        ("ends", "First 4 + last 4 · either"),
                        ("both", "Both ends"),
                        ("joined", "One 8-letter word"),
                    ]),
                );
            }
            _ => {
                ui.horizontal(|u| {
                    label(u, "CHARACTERS");
                    let mut length = self.view.zone_len.to_string();
                    select(
                        u,
                        "zone-length",
                        &mut length,
                        &(4..=10)
                            .map(|n| (n.to_string(), format!("{n} characters")))
                            .collect::<Vec<_>>(),
                    );
                    self.view.zone_len = length.parse().unwrap_or(6);
                });
                ui.small(format!(
                    "{} {} address characters",
                    if pos == "last" { "Last" } else { "First" },
                    self.view.zone_len
                ));
                self.s.scope = if pos == "last" && self.view.zone_len == 6 {
                    "suffix".into()
                } else {
                    format!(
                        "{}{}",
                        if pos == "front" { "first" } else { "last" },
                        self.view.zone_len
                    )
                };
            }
        }
    }
    fn setup_browser(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing = Vec2::new(6., 6.);
        ui.spacing_mut().button_padding = Vec2::new(6., 4.);
        ui.spacing_mut().interact_size.y = 30.;
        ui.visuals_mut().widgets.inactive.weak_bg_fill = ui.visuals().extreme_bg_color;
        label(ui, "QUICK SETUP");
        ui.horizontal_wrapped(|ui| {
            for (id, name) in [
                ("ends", "Readable ends"),
                ("suffix", "Strong suffix"),
                ("suffix-repeat", "Last 6 repeats"),
                ("tier3", "Epic+"),
                ("tier4", "Legendary+"),
                ("tier5", "Mythic+"),
                ("tier6", "Godlike"),
                ("repeat", "Repeat hunt"),
                ("reset", "↻"),
            ] {
                if ui.button(name).clicked() {
                    self.apply_preset(id)
                }
            }
        });
        ui.separator();
        let mut devices = opts(&[
            ("cpu", "CPU workers"),
            ("all", "All GPUs"),
            ("hybrid", "CPU + all GPUs"),
        ]);
        for d in self.cat["devices"].as_array().into_iter().flatten() {
            devices.push((
                d["index"].to_string(),
                format!("GPU {} · {}", d["index"], string(d, "name")),
            ));
        }
        ui.columns(2, |c| {
            field(&mut c[0], "NETWORK", |u| {
                select(
                    u,
                    "network",
                    &mut self.s.chain,
                    &opts(&[
                        ("sol", "Solana"),
                        ("eth", "Ethereum / EVM"),
                        ("btc", "Bitcoin · Native SegWit"),
                    ]),
                )
            });
            field(&mut c[1], "GENERATION MODE", |u| {
                select(
                    u,
                    "gen",
                    &mut self.s.generation,
                    &opts(&[
                        ("private-key", "Fast · private key only"),
                        ("recovery-phrase", "Recovery phrase + key"),
                    ]),
                )
            });
        });
        ui.columns(2, |c| {
            field(&mut c[0], "PROCESSOR", |u| {
                select(u, "device", &mut self.s.processor, &devices)
            });
            field(&mut c[1], "CPU WORKERS", |u| {
                u.add_enabled_ui(
                    ["cpu", "hybrid"].contains(&self.s.processor.as_str()),
                    |u| {
                        let mut workers = self.s.workers.to_string();
                        select(
                            u,
                            "cpu-workers",
                            &mut workers,
                            &(1..=32)
                                .map(|n| {
                                    (
                                        n.to_string(),
                                        format!("{n} worker{}", if n == 1 { "" } else { "s" }),
                                    )
                                })
                                .collect::<Vec<_>>(),
                        );
                        self.s.workers = workers.parse().unwrap_or(self.s.workers);
                    },
                );
            });
        });
        if self.s.processor != "cpu" {
            field(ui, "GPU WORKLOAD", |u| {
                u.add(egui::Slider::new(&mut self.s.gpu_workload, 1..=100).suffix("%"))
                    .on_hover_text("Applies to each selected GPU on the next run. 100% runs batches without an added pause. Measured GPU usage can vary.");
            });
        }
        let exact = matches!(self.s.mode.as_str(), "exact" | "pack_exact");
        ui.add_enabled_ui(!exact, |ui| {
            ui.columns(2, |c| {
                field(&mut c[0],"SEARCH ZONE",|u|self.zone(u));
                field(&mut c[1], "COLLECT / KEEP", |u| {
                    u.add_sized(
                        [u.available_width(), 27.],
                        egui::DragValue::new(&mut self.s.target).range(1..=999999),
                    );
                });
            });
            ui.columns(2, |c| {
                field(&mut c[0], "STARTS WITH", |u| {
                    network_edit(
                        u,
                        &mut self.s.prefix,
                        &self.s.chain,
                        "e.g. sol",
                        false,
                        false,
                    );
                });
                field(&mut c[1], "ENDS WITH", |u| {
                    network_edit(
                        u,
                        &mut self.s.suffix,
                        &self.s.chain,
                        "e.g. moon",
                        false,
                        false,
                    );
                });
            });
            ui.columns(2, |c| {
                field(&mut c[0], "MIN. RARITY", |u| {
                    rank(u, "hunt-rank", &mut self.s.rank, &self.cat)
                });
                field(&mut c[1], "COLLECTION MODE", |u| {
                    let mut mode = if self.s.single {
                        "single"
                    } else if self.s.best {
                        "best"
                    } else {
                        "fill"
                    }
                    .into();
                    select(
                        u,
                        "collection-mode",
                        &mut mode,
                        &opts(&[
                            ("single", "Single result"),
                            ("fill", "Fill and stop"),
                            ("best", "Keep the best"),
                        ]),
                    );
                    self.s.single = mode == "single";
                    self.s.best = mode == "best";
                });
            });
            ui.columns(2,|c| {
                field(&mut c[0], "REQUIRED REPEAT", |u| {
                    let mut r = self.s.repeat.to_string();
                    let mut options = opts(&[("0", "No requirement")]);
                    options.extend(
                        [3, 4, 5, 6, 7, 8, 9, 10, 12, 16]
                            .map(|i| (i.to_string(), format!("{i}+ repeats"))),
                    );
                    select(u, "required", &mut r, &options);
                    self.s.repeat = r.parse().unwrap_or(0);
                });
                c[1].vertical(|u|{u.add_space(17.);u.checkbox(&mut self.s.ignore_repeats,"Ignore repeats (2–7)");});
            });
            label(ui, "SEARCH MATCH STYLE");
            ui.horizontal_wrapped(|u| {
                if u.selectable_label(self.s.styles.is_empty(), "Any style")
                    .clicked()
                {
                    self.s.styles.clear()
                }
                for (key,name) in pairs(&self.cat["styles"]) {
                    let on=self.s.styles.contains(&key);
                    if chip(u,on,name).clicked(){if on{self.s.styles.retain(|k|k!=&key);}else{self.s.styles.push(key);}}
                }
            });
            ui.small("Selected styles match either · Solana CAPS allows i/o; lowercase allows L · overflow stays independent");
        });
        label(ui, "EXACT WORD LIST");
        let mut source = match self.s.mode.as_str() {
            "exact" => self.s.slot.to_string(),
            "pack_exact" => "packs".into(),
            "any" => "any".into(),
            _ => "off".into(),
        };
        let mut sources = opts(&[
            ("off", "Off · normal hunt"),
            ("any", "Off · any wallet"),
            ("packs", "Selected word packs"),
        ]);
        sources.extend((0..5).map(|i| (i.to_string(), format!("Custom list {}", i + 1))));
        select(ui, "source", &mut source, &sources);
        self.s.mode = match source.as_str() {
            "off" => "filtered",
            "any" => "any",
            "packs" => "pack_exact",
            _ => {
                self.s.slot = source.parse().unwrap_or(0);
                "exact"
            }
        }
        .into();
        if self.s.mode == "exact" {
            let slot = &mut self.s.lists[self.s.slot];
            let edited = ui
                .add(
                    egui::TextEdit::multiline(&mut slot.text)
                        .desired_rows(2)
                        .desired_width(f32::INFINITY)
                        .hint_text("Paste targets separated by lines, spaces, or commas"),
                )
                .changed();
            if edited {
                self.loaded_slot = None;
            }
            label(ui, "ADD WORD FILES");
            if ui.button("Choose files…").clicked() {
                if let Some(paths) = rfd::FileDialog::new().pick_files() {
                    for p in paths {
                        if !slot.files.contains(&p) {
                            slot.files.push(p);
                            self.loaded_slot = None;
                        }
                    }
                }
            }
            let mut rem = None;
            for (i, p) in slot.files.iter().enumerate() {
                ui.horizontal_wrapped(|u| {
                    if u.small_button("×")
                        .on_hover_text("Remove selected file from list")
                        .clicked()
                    {
                        rem = Some(i);
                    }
                    u.small(p.file_name().unwrap_or_default().to_string_lossy());
                });
            }
            if let Some(i) = rem {
                slot.files.remove(i);
                self.loaded_slot = None;
            }
            if ui
                .add_enabled(
                    self.online && !self.busy,
                    egui::Button::new("Load word list"),
                )
                .clicked()
            {
                self.start(true);
            }
            if self.loaded_slot.as_ref().is_some_and(|(slot, chain, cpu)| {
                *slot == self.s.slot
                    && *chain == self.s.chain
                    && *cpu == (self.s.processor == "cpu")
            }) {
                ui.small(&self.status);
            } else {
                ui.small("Load now, or select Start generating to load and then hunt.");
            }
        }
        if self.s.mode != "exact" {
            ui.small("Choose a list to collect every exact match until you stop.");
        }
        label(ui, "DIRECT WORDS · MATCH ANY");
        ui.add_enabled_ui(!exact, |u| {
            network_edit(
                u,
                &mut self.s.direct,
                &self.s.chain,
                "example, search, words",
                true,
                false,
            )
        });
        ui.small("Comma-separated alternatives · any rarity · red characters cannot be searched on this network");
        ui.separator();
        sidebar_section(ui, "Custom words & matching", |u| {
            label(u, "CUSTOM WORDS · OPTIONAL");
            network_edit(
                u,
                &mut self.s.custom,
                &self.s.chain,
                "Extra words, separated by spaces or commas",
                true,
                true,
            );
            u.small(
                "Starts with / Ends with are searched automatically. No need to repeat them here.",
            );
            u.checkbox(&mut self.s.fit, "Fit typed words to the selected end");
            u.checkbox(&mut self.s.leet, "Look-alike matching");
            u.checkbox(&mut self.s.only, "Word & pattern matches only");
            u.small("Both end filters must match. Typed ends bypass minimum rarity; repeat requirements still apply.");
        });
        ui.separator();
        sidebar_section(ui, "Rare-find overflow", |u| {
            u.columns(2, |c| {
                field(&mut c[0], "RARE-FIND MIN. RARITY", |u| {
                    let mut r = self.s.overflow.to_string();
                    select(
                        u,
                        "overflow",
                        &mut r,
                        &opts(&[
                            ("0", "Off"),
                            ("4", "Legendary+"),
                            ("5", "Mythic+"),
                            ("6", "Godlike"),
                        ]),
                    );
                    self.s.overflow = r.parse().unwrap_or(0);
                });
                field(&mut c[1], "OVERFLOW LIMIT", |u| {
                    u.add_sized(
                        [u.available_width(), 30.],
                        egui::DragValue::new(&mut self.s.overflow_limit).range(1..=999999),
                    );
                });
            });
            u.columns(2, |c| {
                field(&mut c[0], "OVERFLOW WORD SOURCE", |u| {
                    select(
                        u,
                        "overflow-source",
                        &mut self.s.overflow_source,
                        &opts(&[
                            ("builtin", "Built-in core"),
                            ("library", "Selected library + custom words"),
                            ("search", "Current search words"),
                            ("custom", "Overflow words only"),
                        ]),
                    );
                });
                field(&mut c[1], "MIN. WORD LENGTH", |u| {
                    u.add_sized(
                        [u.available_width(), 30.],
                        egui::DragValue::new(&mut self.s.overflow_min).range(2..=12),
                    );
                });
            });
            if self.s.overflow_source == "custom" {
                network_edit(
                    u,
                    &mut self.s.overflow_words,
                    &self.s.chain,
                    "",
                    true,
                    false,
                );
            }
            select(
                u,
                "overflow-zone",
                &mut self.s.overflow_scope,
                &pairs(&self.cat["zones"]),
            );

            u.checkbox(&mut self.s.overflow_leet, "Look-alike matching");
            u.checkbox(&mut self.s.overflow_ignore, "Exclude repeat runs (3+)");
        });
        sidebar_section(ui, "Word library & advanced", |u| {
            field(u, "MINIMUM WORD LENGTH", |u| {
                u.add(egui::DragValue::new(&mut self.s.min_length).range(2..=10));
            });
            u.checkbox(&mut self.s.library, "Use selected word packs");
            let packs = pairs(&self.cat["packs"]);
            u.horizontal(|u| {
                if u.button("Enable all").clicked() {
                    self.s.library = true;
                    self.s.packs = packs.iter().map(|p| p.0.clone()).collect();
                }
                if u.button("Disable all").clicked() {
                    self.s.packs.clear();
                }
            });
            checks(u, &mut self.s.packs, &packs);
        });
        sidebar_section(ui, "Network & GPU information", |u| {
            u.label(format!(
                "{} GPU(s) detected",
                self.cat["devices"].as_array().map_or(0, Vec::len)
            ));
            for d in self.cat["devices"].as_array().into_iter().flatten() {
                u.label(string(d, "name"));
            }
            u.small("GPU results are independently verified before saving.");
        });
    }
    fn hunt_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|u| {
            label(u, "VANITY SEARCH");
            u.with_layout(Layout::right_to_left(Align::Center), |u| {
                u.strong("Configure your hunt");
            });
        });
        let title = if self.busy {
            if self.prepared {
                "■ Stop hunt"
            } else {
                "Cancel preparation"
            }
        } else {
            "✦ Start generating"
        };
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 39.), egui::Sense::click());
        let start = if self.busy {
            color(0xffa589)
        } else {
            accent(ui)
        };
        let end = if self.busy {
            color(0xffbf99)
        } else if self.s.forest {
            color(0x87d995)
        } else {
            color(0x9aa8ff)
        };
        let steps = 64;
        for step in 0..steps {
            let fraction = step as f32 / steps as f32;
            let mut strip = rect;
            strip.min.x += rect.width() * fraction;
            strip.max.x = rect.left() + rect.width() * (step + 1) as f32 / steps as f32;
            let shade = Color32::from(
                egui::Rgba::from(start) * (1. - fraction) + egui::Rgba::from(end) * fraction,
            );
            ui.painter().with_clip_rect(strip).rect_filled(
                rect,
                8.,
                if self.online {
                    shade
                } else {
                    shade.gamma_multiply(0.55)
                },
            );
        }
        if !self.busy {
            ui.painter().text(
                rect.right_center() - Vec2::new(12., 0.),
                egui::Align2::RIGHT_CENTER,
                "→",
                FontId::proportional(14.),
                color(0x081124),
            );
        }
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            title,
            bold(ui, 14.),
            color(0x081124),
        );
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, self.online, title)
        });
        if self.online
            && (response.clicked()
                || (response.has_focus()
                    && ui.input(|i| {
                        i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space)
                    })))
        {
            if self.busy {
                if let Some(e) = &mut self.eng {
                    e.stop();
                }
                self.start_when_ready = false;
                self.manual_load = false;
                self.status = "Stopping…".into();
            } else {
                self.start(false);
            }
        }
        if self.busy && !self.prepared {
            ui.add(
                egui::ProgressBar::new(self.load_fraction)
                    .desired_width(ui.available_width())
                    .animate(true),
            );
            ui.small(&self.status);
            if self.manual_load {
                ui.checkbox(&mut self.start_when_ready, "Start generating when ready");
            }
        }
    }
}
fn seconds(ms: u64) -> String {
    let s = ms / 1000;
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}
fn pos_buttons(ui: &mut egui::Ui, filters: &mut Value) {
    let old = string(filters, "position");
    let mut pos = "all";
    let mut style = "all";
    for v in old.split(':') {
        if ["first", "middle", "last"].contains(&v) {
            pos = v
        } else if v != "all" {
            style = v
        }
    }
    ui.horizontal_wrapped(|u| {
        label(u, "MATCH POSITION");
        for (id, text) in POS {
            let sel = if *id == "all" {
                pos == "all" && style == "all"
            } else {
                pos == *id || style == *id
            };
            if chip(u, sel, *text).clicked() {
                if *id == "all" {
                    pos = "all";
                    style = "all";
                } else if ["first", "middle", "last"].contains(id) {
                    pos = if sel { "all" } else { id }
                } else {
                    style = if sel { "all" } else { id }
                }
                filters["position"] = json!(if style == "all" {
                    pos.into()
                } else {
                    format!("{pos}:{style}")
                });
            }
        }
    });
}
fn key_select(ui: &mut egui::Ui, filters: &mut Value, key: &str, items: &[(String, String)]) {
    let mut val = if filters[key].is_number() {
        filters[key].to_string()
    } else {
        string(filters, key)
    };
    let old = val.clone();
    ui.scope(|u| {
        if key == "pageSize" {
            u.set_max_width(116.);
        }
        select(u, key, &mut val, items);
    });
    if val != old {
        filters[key] = if filters[key].is_number() {
            json!(val.parse::<u32>().unwrap_or(0))
        } else {
            json!(val)
        };
    }
}
fn address(ui: &mut egui::Ui, w: &Value, compact: bool) -> egui::Response {
    let text = string(w, "address");
    let ranges = w["highlights"].as_array().cloned().unwrap_or_default();
    let mut job = LayoutJob::default();
    let mut hidden = false;
    let head = w["display"]["head"].as_u64().unwrap_or(6) as usize;
    let tail = w["display"]["tail"].as_u64().unwrap_or(6) as usize;
    for (i, c) in text.char_indices() {
        let mut hit = false;
        let mut near = false;
        for h in &ranges {
            let a = number(h, "start") as usize;
            let b = number(h, "end") as usize;
            hit |= a <= i && i < b;
            near |= a <= i + 1 && i <= b;
        }
        let elide = compact && i >= head && i + tail < text.len() && !near;
        if elide && hidden {
            continue;
        }
        hidden = elide;
        let mut buffer = [0; 4];
        job.append(
            if elide {
                "…"
            } else {
                c.encode_utf8(&mut buffer)
            },
            0.,
            TextFormat {
                font_id: FontId::monospace(14.),
                color: if hit {
                    color(0x081124)
                } else {
                    ui.visuals().text_color()
                },
                background: if hit {
                    accent(ui)
                } else {
                    Color32::TRANSPARENT
                },
                ..Default::default()
            },
        );
    }
    let label = egui::Label::new(job).wrap();
    if compact {
        ui.add(label.selectable(false).sense(egui::Sense::click()))
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Inspect wallet")
    } else {
        ui.add(label.selectable(true))
    }
}
impl App {
    fn header(&mut self, ui: &mut egui::Ui) {
        let generator = self.tab == 0;
        let wide = ui.available_width() > 1030.;
        let with_intro = generator && ui.available_width() > 795.;
        let brand_font = bold(ui, 24.);
        let heading_font = bold(ui, 19.);
        let (bar, _) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), if generator { 64. } else { 56. }),
            egui::Sense::hover(),
        );
        let at = |left: f32, width: f32| {
            egui::UiBuilder::new()
                .max_rect(egui::Rect::from_min_size(
                    bar.left_top() + Vec2::new(left, 0.),
                    Vec2::new(width, bar.height()),
                ))
                .layout(Layout::left_to_right(Align::Center))
        };
        let brand = ui
            .scope_builder(at(0., 245.), |u| {
                if generator {
                    let (logo, _) = u.allocate_exact_size(Vec2::splat(39.), egui::Sense::hover());
                    let start = if self.s.forest {
                        color(0xc0fa80)
                    } else {
                        color(0x80ddff)
                    };
                    let end = if self.s.forest {
                        start
                    } else {
                        color(0xb6a0ff)
                    };
                    for i in 0..39 {
                        let x = logo.left() + i as f32;
                        let clip = egui::Rect::from_min_max(
                            egui::pos2(x, logo.top()),
                            egui::pos2(x + 1., logo.bottom()),
                        );
                        let shade = egui::Rgba::from(start) * (1. - i as f32 / 38.)
                            + egui::Rgba::from(end) * (i as f32 / 38.);
                        u.painter().with_clip_rect(clip).rect_filled(
                            logo,
                            9.,
                            Color32::from(shade),
                        );
                    }
                    u.painter().text(
                        logo.center(),
                        egui::Align2::CENTER_CENTER,
                        "✦",
                        FontId::proportional(28.),
                        color(0x0b1025),
                    );
                } else {
                    u.label(RichText::new("✦").size(21.));
                }
                u.label(RichText::new("XA Wallet Generator").font(brand_font));
            })
            .response;
        if ui
            .interact(brand.rect, ui.id().with("brand-home"), egui::Sense::click())
            .clicked()
            && !generator
        {
            self.tab = 0;
            self.session_query();
        }
        let mut left = brand.rect.right() - bar.left() + 16.;
        if generator && wide {
            let badge = ui
                .scope_builder(at(left, 85.), |u| {
                    let (line, _) = u.allocate_exact_size(Vec2::new(1., 17.), egui::Sense::hover());
                    u.painter()
                        .rect_filled(line, 0., u.visuals().window_stroke.color);
                    u.small("VANITY LAB");
                })
                .response;
            left = badge.rect.right() - bar.left() + 15.;
        }
        let width = bar.width();
        let theme_width = 83.;
        let stats_width = if wide { 184. } else { 151. };
        let saved_width = 126.;
        let stats_left = if generator {
            width - theme_width - saved_width - stats_width - 24.
        } else {
            (width * 0.69).min(width - theme_width - stats_width - 12.)
        };
        let stack = |left: f32, width: f32, height: f32| {
            egui::UiBuilder::new()
                .max_rect(egui::Rect::from_min_size(
                    egui::pos2(bar.left() + left, bar.center().y - height / 2.),
                    Vec2::new(width, height),
                ))
                .layout(Layout::top_down(Align::LEFT))
        };
        if with_intro {
            ui.scope_builder(stack(left, (stats_left - left - 10.).max(180.), 36.), |u| {
                u.vertical(|u| {
                    let mut job = LayoutJob::default();
                    for (text, shade) in [
                        ("Find your ", u.visuals().text_color()),
                        ("one in a million.", accent(u)),
                    ] {
                        job.append(
                            text,
                            0.,
                            TextFormat {
                                font_id: heading_font.clone(),
                                color: shade,
                                ..Default::default()
                            },
                        );
                    }
                    u.label(job);
                    u.label(
                        RichText::new(
                            "Generate fresh wallets. Hunt meaningful addresses. Keep the gems.",
                        )
                        .size(10.)
                        .weak(),
                    );
                });
            });
        }
        if !generator {
            let nav_left = ((width - 205.) * 0.45)
                .min(stats_left - 186.)
                .max(left - 8.);
            ui.scope_builder(at(nav_left, 205.), |u| {
                if u.button("Generator").clicked() {
                    self.tab = 0;
                    self.session_query();
                }
                if u.button("Saved collection").clicked() {
                    self.refresh();
                }
            });
        }
        ui.scope_builder(stack(stats_left, stats_width, 28.), |u| {
            u.vertical(|u| {
                u.spacing_mut().item_spacing.y = 2.;
                let checked = string(&self.totals, "checked")
                    .parse::<u64>()
                    .map(fmt)
                    .unwrap_or_else(|_| "—".into());
                let ms = string(&self.totals, "elapsedMs")
                    .parse::<f64>()
                    .unwrap_or_default();
                for (label, value) in [
                    ("Total Wallets Checked: ", checked),
                    ("Total Run Time: ", format!("{:.3} hours", ms / 3600000.)),
                ] {
                    let mut job = LayoutJob::default();
                    job.append(
                        label,
                        0.,
                        TextFormat {
                            font_id: FontId::proportional(10.),
                            color: u.visuals().weak_text_color(),
                            ..Default::default()
                        },
                    );
                    job.append(
                        &value,
                        0.,
                        TextFormat {
                            font_id: FontId::proportional(11.),
                            color: accent(u),
                            ..Default::default()
                        },
                    );
                    u.add(egui::Label::new(job).extend());
                }
            });
        });
        if generator {
            ui.scope_builder(
                at(width - theme_width - saved_width - 8., saved_width),
                |u| {
                    if u.button("Saved collection ↗").clicked() {
                        self.tab = 1;
                        self.refresh();
                    }
                },
            );
        }
        ui.scope_builder(at(width - theme_width, theme_width), |u| {
            if u.button(if self.s.forest {
                "Theme: Forest"
            } else {
                "Theme: Dark"
            })
            .clicked()
            {
                self.s.forest = !self.s.forest;
            }
        });
    }
    fn stats(&mut self, ui: &mut egui::Ui) {
        panel(ui).show(ui, |u| {
            u.set_width(u.available_width());
            u.horizontal_wrapped(|u| {
                label(u, "CURRENT SEARCH");
                let desc = match self.s.mode.as_str() {
                    "exact" => format!(
                        "Custom list {} · Exact text · Collect until Stop",
                        self.s.slot + 1
                    ),
                    "pack_exact" => "Selected word packs · Exact text · Collect until Stop".into(),
                    "any" => "Any wallet".into(),
                    _ => format!(
                        "{} · {} · Collect {}",
                        self.s.scope,
                        NAMES[self.s.rank.min(6) as usize],
                        fmt(self.s.target.into())
                    ),
                };
                if self.s.mode == "filtered" {
                    u.small(format!(
                        "{} dictionary words · {desc}",
                        fmt(self.view.eligible)
                    ));
                } else {
                    u.small(desc);
                }
            });
            let p = self.odds;
            let chance = if self.attempts > 0 && p > 0. {
                -((self.attempts as f64) * (-p.min(1.)).ln_1p()).exp_m1()
            } else {
                0.
            };
            u.horizontal(|u| {
                label(u, "EST. CHANCE");
                u.add(
                    egui::ProgressBar::new(chance.clamp(0., 1.) as f32)
                        .desired_width((u.available_width() - 72.).max(60.))
                        .desired_height(9.)
                        .fill(accent(u)),
                );
                u.small(format!("{:.1}%", chance * 100.));
            });
            u.horizontal_wrapped(|u| {
                if p > 0. {
                    let trials = ((-(self.s.chance as f64 / 100.)).ln_1p() / (-p).ln_1p())
                        .ceil()
                        .max(1.);
                    u.small(format!(
                        "1 in {:.0} per address · {:.0} checks for {}%",
                        1. / p,
                        trials,
                        self.s.chance
                    ));
                } else {
                    u.small("Pattern estimate unavailable");
                }
                u.small(format!("Run time: {}", seconds(self.view.elapsed)));
                u.small(format!("{} search matches", fmt(self.view.hunt_hits)));
                egui::ComboBox::from_id_salt("chance")
                    .width(55.)
                    .selected_text(format!("{}%", self.s.chance))
                    .show_ui(u, |u| {
                        for n in [25, 50, 75, 90, 95, 99] {
                            u.selectable_value(&mut self.s.chance, n, format!("{n}%"));
                        }
                    });
            });
            u.separator();
            u.columns(3, |c| {
                field(&mut c[0], "ADDRESSES CHECKED", |u| {
                    u.strong(fmt(self.view.checked));
                    u.small(format!("{} addresses / sec", fmt(self.rate as u64)));
                });
                field(&mut c[1], "WALLETS COLLECTED", |u| {
                    u.strong(fmt(number(&self.view.data, "primary")));
                });
                field(&mut c[2], "BEST DISCOVERY", |u| {
                    u.strong(self.view.data["best"].as_str().unwrap_or("—"));
                });
            });
        });
    }
    fn wallet_grid(&mut self, ui: &mut egui::Ui, wallets: &[Value]) {
        let count = ((ui.available_width() + 8.) / 265.).floor().clamp(1., 5.) as usize;
        for row in wallets.chunks(count) {
            ui.columns(count, |columns| {
                for (col, wallet) in columns.iter_mut().zip(row) {
                    panel(col).inner_margin(Margin::same(9)).show(col, |u| {
                        u.set_width(u.available_width());
                        self.wallet_card(u, wallet);
                    });
                }
            });
        }
    }
    fn inspect_wallet(&mut self, w: &Value) {
        self.command(
            json!({"type":"reveal","id":format!("{}:{}",string(w,"chain"),string(w,"address"))}),
        );
    }
    fn wallet_card(&mut self, ui: &mut egui::Ui, w: &Value) {
        let chain = string(w, "chain");
        let hits = w["hits"].as_array().cloned().unwrap_or_default();
        let streak = number(w, "streak");
        let length = hits
            .iter()
            .filter_map(Value::as_str)
            .map(str::len)
            .max()
            .unwrap_or(0)
            .max(streak as usize);
        ui.horizontal_wrapped(|u| {
            if address(u, w, true).clicked() {
                self.inspect_wallet(w);
            }
            if chain == "sol" && length >= 2 {
                u.colored_label(
                    accent(u),
                    format!("Est. {} SOL", 2f64.powi(length as i32 - 6)),
                )
                .on_hover_text("Custom asking-price estimate based on length");
            }
        });
        ui.horizontal_wrapped(|u| {
            pill(u, &chain.to_uppercase());
            u.colored_label(
                COLORS[number(w, "level").min(6) as usize],
                string(w, "rank"),
            );
            u.small(if w["hasPhrase"] == true {
                "Phrase"
            } else {
                "Key only"
            });
            u.small(format!("{:.1} pts", w["score"].as_f64().unwrap_or(0.)));
            if let Some(ms) = w["discoveryElapsedMs"].as_u64() {
                u.small(format!("{:.2} min", ms as f64 / 60000.));
            }
            if let Some(bits) = w["quality"]["difficultyBits"].as_f64() {
                u.small(format!("≈1:{:.2e}", bits.exp2()));
            }
            if hits.len() + usize::from(streak >= 3) >= 2 || number(w, "matchCount") >= 2 {
                pill(u, "Multi");
            } else if let Some(hit) = hits.first().and_then(Value::as_str) {
                pill(u, hit);
            } else if streak >= 3 {
                pill(u, &format!("{streak} repeats"));
            }
        });
        ui.allocate_ui_with_layout(
            Vec2::new(ui.available_width(), 24.),
            Layout::right_to_left(Align::Center),
            |u| {
                if u.small_button("⌕  Inspect").clicked() {
                    self.inspect_wallet(w);
                }
            },
        );
    }
    fn filters_browser(&mut self, ui: &mut egui::Ui, saved: bool) {
        let i = saved as usize;
        let f = if saved {
            &mut self.filters
        } else {
            &mut self.view.result
        };
        let before = f.clone();
        let cats = {
            let mut c = opts(&[("all", "All word categories")]);
            c.extend(pairs(&self.cat["packs"]));
            c
        };
        let ranks: Vec<_> = NAMES
            .iter()
            .enumerate()
            .map(|(n, name)| {
                (
                    n.to_string(),
                    if n == 0 {
                        "Any rarity".into()
                    } else {
                        format!("{name} +")
                    },
                )
            })
            .collect();
        let repeats = [3, 4, 5, 6, 7, 8, 9, 10, 12, 16].map(|n| (n.to_string(), format!("{n}+")));
        ui.horizontal_wrapped(|u| {
            if saved {
                let width = (u.available_width() - 665.).clamp(150., 650.);
                u.vertical(|u| {
                    label(u, "SEARCH WORDS / ADDRESS");
                    let mut q = string(f, "query");
                    u.add(
                        egui::TextEdit::singleline(&mut q)
                            .desired_width(width)
                            .hint_text("Words or address · 5 ↔ s, 1 ↔ i/l"),
                    );
                    f["query"] = json!(q);
                });
                let mut e = f["exactText"] == true;
                u.checkbox(&mut e, "Exact text");
                f["exactText"] = json!(e);
            }
            if !saved {
                u.small(&self.status);
                for (k, l) in [
                    ("showWords", "Show words"),
                    ("showRepeated", "Show repeated"),
                ] {
                    let mut on = f[k] == true;
                    u.checkbox(&mut on, l);
                    f[k] = json!(on);
                }
            }
            for (k, l, items) in [
                ("minRank", "MIN. RARITY", ranks),
                (
                    "chain",
                    "NETWORK",
                    opts(&[
                        ("all", "All networks"),
                        ("sol", "Solana"),
                        ("eth", "Ethereum / EVM"),
                        ("btc", "Bitcoin"),
                    ]),
                ),
                (
                    "kind",
                    "SHOW",
                    opts(&[
                        ("all", "All wallets"),
                        ("words", "Word matches"),
                        ("repeats", "Repeaters"),
                    ]),
                ),
                ("minRepeat", "REPEAT MIN.", repeats.to_vec()),
                ("sort", "SORT", opts(SORT)),
            ] {
                if !saved && ["chain", "kind"].contains(&k) {
                    continue;
                }
                u.vertical(|u| {
                    u.set_max_width(if k == "sort" { 128. } else { 95. });
                    label(u, l);
                    key_select(u, f, k, &items);
                });
            }
        });
        ui.separator();
        if saved {
            pos_buttons(ui, f);
            ui.separator();
        }
        let category = |u: &mut egui::Ui| {
            let mut k = string(f, "category");
            chips(u, &mut k, &cats);
            f["category"] = json!(k);
        };
        if saved {
            let mut category = category;
            category(ui);
        } else {
            section(ui, "Word category", false, category);
            ui.separator();
            ui.horizontal_wrapped(|u| {
                label(u, "REPEATERS ONLY");
                for n in [3, 8, 9, 10, 12, 16] {
                    if u.selectable_label(
                        f["showWords"] == false && number(f, "minRepeat") == n,
                        if n == 3 {
                            "All repeaters".into()
                        } else {
                            format!("{n}+ repeats")
                        },
                    )
                    .clicked()
                    {
                        f["showWords"] = json!(false);
                        f["showRepeated"] = json!(true);
                        f["minRepeat"] = json!(n);
                    }
                }
            });
            ui.separator();
            pos_buttons(ui, f);
        }
        ui.separator();
        let open = section(ui, "Matching words", false, |u| {
            u.horizontal_wrapped(|u| {
                u.add(
                    egui::TextEdit::singleline(&mut self.view.word_search[i])
                        .hint_text("Find a matched word…"),
                );
                chips(
                    u,
                    &mut self.view.word_order[i],
                    &opts(&[
                        ("az", "A–Z"),
                        ("count", "Most results"),
                        ("rarity", "Highest rarity"),
                        ("length", "Longest word"),
                        ("repeat", "Most repeated"),
                    ]),
                );
                if u.button("All words").clicked() {
                    f["matchWord"] = json!("");
                }
            });
            let response = if saved { &self.saved } else { &self.view.data };
            let mut words: Vec<_> = response["words"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|v| {
                    v[0].as_str()
                        .unwrap_or("")
                        .contains(&self.view.word_search[i].to_lowercase())
                })
                .collect();
            let order = self.view.word_order[i].as_str();
            words.sort_by(|a, b| {
                let val = |v: &Value| match order {
                    "count" => v[1].as_f64().unwrap_or(0.),
                    "rarity" => v[3].as_f64().unwrap_or(0.),
                    "repeat" => v[4].as_f64().unwrap_or(0.),
                    "length" => v[0].as_str().unwrap_or("").len() as f64,
                    _ => 0.,
                };
                val(b)
                    .total_cmp(&val(a))
                    .then_with(|| a[0].as_str().cmp(&b[0].as_str()))
            });
            egui::ScrollArea::vertical()
                .id_salt(("facets", saved))
                .max_height(150.)
                .show(u, |u| {
                    u.horizontal_wrapped(|u| {
                        for v in words {
                            if u.selectable_label(
                                f["matchWord"] == v[0],
                                format!("{} · {}", v[0].as_str().unwrap_or(""), v[1]),
                            )
                            .clicked()
                            {
                                f["matchWord"] = if f["matchWord"] == v[0] {
                                    json!("")
                                } else {
                                    v[0].clone()
                                };
                            }
                        }
                    });
                });
        });
        f["includeWords"] = json!(if open { "true" } else { "false" });
        if !saved {
            ui.separator();
            ui.horizontal_wrapped(|u| {
                label(u, "SEARCH RESULTS");
                let mut q = string(f, "query");
                u.add(
                    egui::TextEdit::singleline(&mut q)
                        .desired_width(260.)
                        .hint_text("Search addresses or words, e.g. sol, moon"),
                );
                f["query"] = json!(q);
            });
        }
        if *f != before {
            f["page"] = json!(0);
            if saved {
                self.s.saved_filters = f.clone();
                self.command(json!({"type":"list","filters":self.filters}));
            } else {
                self.s.result_filters = f.clone();
                self.session_query();
            }
        }
    }
    fn pages(&mut self, ui: &mut egui::Ui, saved: bool) {
        let d = if saved { &self.saved } else { &self.view.data };
        let items = number(d, "filtered");
        let size = number(d, "pageSize").max(1);
        let page = number(d, "page");
        let pages = items.div_ceil(size).max(1);
        let f = if saved {
            &mut self.filters
        } else {
            &mut self.view.result
        };
        let before = f.clone();
        ui.horizontal_wrapped(|u| {
            u.small(format!(
                "Page {} / {} · {} wallets",
                page + 1,
                pages,
                fmt(items)
            ));
            if !saved {
                label(u, "SHOW");
                key_select(
                    u,
                    f,
                    "pageSize",
                    &[20, 40, 60, 100].map(|n| (n.to_string(), format!("{n} per page"))),
                );
            }
            if u.add_enabled(page > 0, egui::Button::new("← Previous"))
                .clicked()
            {
                f["page"] = json!(page - 1);
            }
            if u.add_enabled(page + 1 < pages, egui::Button::new("Next →"))
                .clicked()
            {
                f["page"] = json!(page + 1);
            }
        });
        if before != *f {
            if saved {
                self.command(json!({"type":"list","filters":self.filters}));
            } else {
                self.s.result_filters = f.clone();
                self.session_query();
            }
        }
    }
    fn results(&mut self, ui: &mut egui::Ui) {
        self.stats(ui);
        ui.add_space(8.);
        panel(ui).show(ui,|u|{
 u.set_width(u.available_width());u.horizontal_wrapped(|u|{for(k,label,n)in [("search","Search matches",number(&self.view.data,"primary")),("rare","Rare finds",number(&self.view.data,"overflow"))]{if u.selectable_label(self.view.group==k,format!("{label}     {}",fmt(n))).clicked(){self.view.group=k.into();self.view.result["page"]=json!(0);self.session_query();}}u.small(if self.view.group=="rare"{"Independently captured rare finds"}else{"Your primary search matches"});});
 u.separator();u.horizontal_wrapped(|u|{u.heading("Your collection");pill(u,&fmt(number(&self.view.data,"total")));for(g,name)in [(self.view.group.clone(),"↓ Export collection"),("both".into(),"↓ Export both")]{if u.add_enabled(number(&self.view.data,if g=="both"{"primary"}else{"total"})>0 || (g=="both"&&number(&self.view.data,"overflow")>0),egui::Button::new(name)).clicked(){self.command(json!({"type":"exportSession","group":g,"importBatch":self.s.import_export}));}}u.checkbox(&mut self.s.import_export,"Also import into Saved collection");for(g,name)in [(self.view.group.clone(),"Clear"),("both".into(),"Clear both")]{if u.add_enabled(!self.busy&&(number(&self.view.data,"primary")+number(&self.view.data,"overflow")>0),egui::Button::new(name)).clicked(){self.view.confirm_clear=Some(g);}}});
 u.separator();self.filters_browser(u,false);u.separator();let rows=self.view.data["wallets"].as_array().cloned().unwrap_or_default();
 if rows.is_empty(){u.add_space(16.);u.vertical_centered(|u|{u.label(RichText::new("✧").size(34.).color(accent(u)));u.strong(if self.busy{"Looking for your next gem…"}else if number(&self.view.data,"total")>0{"No wallets match these filters."}else{"Great wallets start with a little luck."});u.small("Choose a network, set your filters, and start the hunt.");});u.add_space(16.);}
 self.wallet_grid(u,&rows);u.separator();self.pages(u,false);
 });
        ui.add_space(8.);
        ui.horizontal_wrapped(|u| {
            for (i, name) in NAMES.iter().enumerate() {
                u.colored_label(COLORS[i], format!("● {name}"));
                u.small(format!("{}+ score", [0, 45, 60, 75, 90, 105, 150][i]));
            }
        });
        ui.separator();
        ui.horizontal_wrapped(|u| {
            label(u, "✦ XA WALLET GENERATOR");
            u.small("Collected wallets auto-save in the project’s saved folder.");
            if u.button("Import guide ↗").clicked() {
                self.view.guide = true;
            }
        });
    }
    fn saved_browser(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|u| {
            u.heading("Saved collection");
            u.add_space((u.available_width() - 500.).max(0.));
            if u.button("Refresh").clicked() {
                self.refresh();
            }
            if u.button("Import export files").clicked() {
                if let Some(files) = rfd::FileDialog::new()
                    .add_filter("Wallet export", &["json"])
                    .pick_files()
                {
                    for path in files {
                        self.command(json!({"type":"import","path":path}));
                    }
                }
            }
            if u.add_enabled(
                number(&self.saved, "filtered") > 0,
                egui::Button::new("Save filtered export"),
            )
            .clicked()
            {
                self.command(json!({"type":"export","selection":{"filters":self.filters}}));
            }
        });
        ui.small("All collected wallets across runs · saved in this project · keys hidden until revealed or exported");
        ui.add_space(8.);
        panel(ui).show(ui, |u| {
            u.set_width(u.available_width());
            egui::CollapsingHeader::new(format!("Imported files    {} batches",self.batches.as_array().map_or(0,Vec::len)))
                .id_salt("imported-files").show(u,|u| {
                    u.checkbox(&mut self.s.auto_confirm_import_delete,"Auto-confirm import deletions")
                        .on_hover_text("Delete an imported batch immediately. Wallets shared with another batch or collected locally are retained.");
                    u.separator();
                    for b in self.batches.as_array().cloned().unwrap_or_default() {
                        u.horizontal_wrapped(|u| {
                            u.strong(string(&b, "filename"));
                            u.small(format!(
                                "{} wallets · {}",
                                b["wallets"],
                                string(&b, "status")
                            ));
                            if u.button(if self.s.auto_confirm_import_delete {"Delete batch"} else {"Delete batch…"}).clicked() {
                                let id=string(&b,"id");
                                if self.s.auto_confirm_import_delete {self.command(json!({"type":"delete","id":id,"batch":true}));}
                                else {self.delete=Some((id,true));}
                            }
                        });
                    }
                },
            );
        });
        ui.add_space(7.);
        panel(ui).show(ui, |u| {
            u.set_width(u.available_width());
            self.filters_browser(u, true);
            u.separator();
            u.small(format!(
                "{} matching / {} saved wallets",
                fmt(number(&self.saved, "filtered")),
                fmt(number(&self.saved, "total"))
            ));
            u.separator();
            let rows = self.saved["wallets"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            if rows.is_empty() {
                u.add_space(23.);
                u.vertical_centered(|u| {
                    u.strong("No saved wallets match.");
                    u.small(
                        "Adjust filters, generate matches, or import an existing wallet export.",
                    );
                });
                u.add_space(23.);
            }
            self.wallet_grid(u, &rows);
            self.pages(u, true);
        });
        ui.small("Filters never delete saved wallets. Exports are written to saved/exports and contain unencrypted private keys.");
    }
    fn wallet_inspector(&mut self, ui: &mut egui::Ui, w: &Value) -> bool {
        ui.set_width((ui.ctx().screen_rect().width() - 90.).clamp(240., 528.));
        ui.set_max_height((ui.ctx().screen_rect().height() - 100.).max(240.));
        ui.spacing_mut().item_spacing.y = 8.;
        let mut close = false;
        ui.horizontal(|u| {
            pill(u, &string(w, "chain").to_uppercase());
            u.colored_label(
                COLORS[number(w, "level").min(6) as usize],
                string(w, "rank"),
            );
            u.with_layout(Layout::right_to_left(Align::Center), |u| {
                close = u.button("×").on_hover_text("Close inspector").clicked();
            });
        });
        ui.heading(if self.tab == 1 {
            "Saved wallet"
        } else {
            "Your wallet, your keys."
        });
        let max_height = (ui.ctx().screen_rect().height() - 220.).max(140.);
        egui::ScrollArea::vertical()
            .id_salt(("wallet-details", w["address"].as_str()))
            .max_height(max_height)
            .show(ui,|u| {
            u.set_width(u.available_width());
            u.colored_label(color(0xeac48c),"Private keys and recovery phrases give full access to funds. Keep them secret. Exports are unencrypted.");
            u.small(format!("Quality {:.1}  ·  Estimated difficulty {:.1} bits  ·  {} independent patterns",w["score"].as_f64().unwrap_or_default(),w["quality"]["difficultyBits"].as_f64().unwrap_or_default(),w["quality"]["independentPatterns"].as_u64().unwrap_or_default()));
            u.separator();
            label(u,"PUBLIC ADDRESS");
            inset(u,|u|{address(u,w,false);});
            label(u,"MATCHED WORDS & PATTERNS");
            u.horizontal_wrapped(|u| {
                let hits=w["hits"].as_array().map(Vec::as_slice).unwrap_or_default();
                for word in hits.iter().filter_map(Value::as_str){pill(u,word);}
                let repeats=number(w,"streak");
                if repeats>=3 {pill(u,&format!("{repeats} repeats"));}
                else if hits.is_empty(){u.weak("None");}
            });
            label(u,"DERIVATION PATH");
            u.monospace(w["path"].as_str().filter(|s| !s.is_empty()).unwrap_or("Direct random key — no derivation path"));
            let phrase=w["phrase"].as_str().filter(|s| !s.is_empty());
            let title=if self.view.revealed {"Hide private details"} else if phrase.is_some() {"Reveal private key and recovery phrase"} else {"Reveal private key"};
            let button=egui::Button::new(RichText::new(title).strong().color(color(0x101829))).fill(accent(u));
            if u.add_sized([u.available_width(),34.],button).clicked(){self.view.revealed = !self.view.revealed;}
            if self.view.revealed {
                label(u,w["format"].as_str().unwrap_or("PRIVATE KEY"));
                inset(u,|u|{u.add(egui::Label::new(RichText::new(string(w,"privateKey")).monospace()).wrap().selectable(true));});
                if let Some(phrase)=phrase {
                    label(u,"RECOVERY PHRASE");
                    inset(u,|u|{u.add(egui::Label::new(RichText::new(phrase).monospace()).wrap().selectable(true));});
                }
            }
        });
        ui.separator();
        let id = format!("{}:{}", string(w, "chain"), string(w, "address"));
        ui.horizontal_wrapped(|u| {
            if u.button("Export this wallet").clicked() {
                self.command(json!({"type":"export","selection":{"ids":[id]}}));
            }
            if self.tab == 1 && u.button("Delete saved wallet…").clicked() {
                self.delete = Some((id, false));
                self.view.revealed = false;
            }
        });
        close
    }
    fn dialogs(&mut self, ctx: &egui::Context) {
        if self.delete.is_none() {
            if let Some(wallet) = self.detail.take() {
                let response = egui::Modal::new("wallet-inspect".into())
                    .backdrop_color(Color32::from_black_alpha(190))
                    .frame(
                        Frame::window(&ctx.style())
                            .inner_margin(Margin::same(24))
                            .corner_radius(12),
                    )
                    .show(ctx, |ui| self.wallet_inspector(ui, &wallet));
                if response.inner || response.should_close() {
                    self.view.revealed = false;
                } else {
                    self.detail = Some(wallet);
                }
            }
        }
        if self.view.guide {
            egui::Window::new("Import into your wallet").open(&mut self.view.guide).show(ctx,|u|{u.label("In Phantom, choose Add / Connect Wallet → Import Private Key, then select Solana or Ethereum. For Bitcoin recovery mode, import the 12-word phrase and choose the first native SegWit (BIP84) account. For Bitcoin Fast, use a wallet that supports native SegWit WIF import or sweeping.");u.label("Verify the displayed address before funding. Back up your private key or recovery phrase securely.");});
        }
        if let Some(g) = self.view.confirm_clear.clone() {
            egui::Window::new("Clear collection?").collapsible(false).show(ctx,|u|{u.label("Clear these results from the generator? Archived wallets remain in Saved collection.");u.horizontal(|u|{if u.button("Cancel").clicked(){self.view.confirm_clear=None;}
if u.button("Clear").clicked(){self.command(json!({"type":"clearSession","group":g,"filters":self.view.result}));self.view.confirm_clear=None;self.session_query();}});});
        }
    }
    pub(super) fn studio(&mut self, ctx: &egui::Context) {
        if self.online
            && !self.busy
            && self.tab == 0
            && self.view.last_preview.elapsed() >= Duration::from_millis(400)
        {
            self.view.last_preview = Instant::now();
            let s = &self.s;
            let preview = json!({"mode":s.mode,"chain":s.chain,"scope":s.scope,"prefix":s.prefix,"suffix":s.suffix,"direct":s.direct,"custom":s.custom,"library":s.library,"packs":s.packs,"leet":s.leet,"fit":s.fit,"min_length":s.min_length,"styles":s.styles});
            if preview != self.view.preview {
                self.command(json!({"type":"preview","settings":preview}));
                self.view.preview = preview;
                self.attempts = 0;
            }
        }
        if self.view.theme != Some(self.s.forest) {
            theme(ctx, self.s.forest);
            self.view.theme = Some(self.s.forest);
        }
        if self.online
            && self.tab == 0
            && self.view.last_query.elapsed() > Duration::from_millis(500)
            && number(&self.view.data, "revision") != self.view.revision
        {
            self.session_query();
        }
        if self.busy && self.view.last_totals.elapsed() > Duration::from_secs(5) {
            self.view.last_totals = Instant::now();
            self.command(json!({"type":"totals"}));
        }
        egui::TopBottomPanel::top("brandbar")
            .frame(
                Frame::new()
                    .fill(if self.s.forest {
                        color(0x0d100e)
                    } else {
                        color(0x090e1b)
                    })
                    .stroke(ctx.style().visuals.window_stroke)
                    .inner_margin(Margin::symmetric(
                        (ctx.screen_rect().width() * 0.03).clamp(14., 60.) as i8,
                        0,
                    )),
            )
            .show(ctx, |u| self.header(u));
        if !self.notice.is_empty() {
            egui::TopBottomPanel::bottom("notice").show(ctx, |u| {
                u.horizontal_wrapped(|u| {
                    u.label(&self.notice);
                    if u.small_button("Dismiss").clicked() {
                        self.notice.clear();
                    }
                });
            });
        }
        let compact = ctx.screen_rect().width() < 900.;
        if self.view.compact != compact {
            self.view.compact = compact;
            self.view.settings_open = !compact;
        }
        if self.tab == 0 && !compact {
            egui::SidePanel::left("hunt-sidebar")
                .resizable(false)
                .exact_width(if ctx.screen_rect().width() > 1100. {
                    366.
                } else {
                    326.
                })
                .frame(
                    Frame::new()
                        .fill(ctx.style().visuals.panel_fill)
                        .inner_margin(Margin::same(10)),
                )
                .show(ctx, |u| {
                    panel(u).show(u, |u| {
                        u.set_width(u.available_width());
                        self.hunt_bar(u);
                        u.separator();
                        egui::ScrollArea::vertical()
                            .id_salt("settings-scroll")
                            .auto_shrink([false, false])
                            .show(u, |u| {
                                u.add_enabled_ui(!self.busy, |u| self.setup_browser(u));
                            });
                    });
                });
        }
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(ctx.style().visuals.panel_fill)
                    .inner_margin(Margin::same(12)),
            )
            .show(ctx, |u| {
                egui::ScrollArea::vertical()
                    .id_salt(("workspace", self.tab))
                    .show(u, |u| {
                        if self.tab == 0 {
                            if compact {
                                panel(u).show(u, |u| {
                                    self.hunt_bar(u);
                                    if u.button("Search settings · Expand / collapse").clicked() {
                                        self.view.settings_open = !self.view.settings_open;
                                    }
                                    if self.view.settings_open {
                                        u.add_enabled_ui(!self.busy, |u| self.setup_browser(u));
                                    }
                                });
                            }
                            self.results(u);
                        } else {
                            self.saved_browser(u);
                        }
                    });
            });
        self.dialogs(ctx);
    }
}
