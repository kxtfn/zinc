use super::*;
use audio::{Row, Snapshot};
use egui::{Button, RichText, Slider, Ui, Vec2};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::time::{Duration, Instant};
fn symbol(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("icons".into()))
}
fn tag(ui: &mut Ui, t: &str) {
    ui.label(
        RichText::new(t)
            .font(theme::semibold(11.5))
            .color(theme::t(ui).text),
    );
}
fn matches_query(rows: &[Row], query: &str) -> bool {
    query.is_empty()
        || rows
            .iter()
            .any(|r| r.name.to_lowercase().contains(query) || r.pid.to_string() == query)
}
#[test]
fn search_matches_session_inside_group() {
    let rows = [
        Row {
            name: "Browser".into(),
            pid: 23,
            ..Default::default()
        },
        Row {
            name: "Музыка".into(),
            pid: 712,
            ..Default::default()
        },
    ];
    for q in ["", "brow", "муз", "712"] {
        assert!(matches_query(&rows, q));
    }
    assert!(!matches_query(&rows, "71"));
}
fn flip(v: &mut Vec<String>, k: String) {
    if v.contains(&k) {
        v.retain(|i| i != &k)
    } else {
        v.push(k)
    }
}
fn panel(ui: &mut Ui, f: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .fill(theme::t(ui).panel)
        .stroke((1., theme::t(ui).line))
        .corner_radius(7)
        .inner_margin(6)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            f(ui);
        });
}
pub fn short_name(name: &str) -> String {
    let part = name
        .split_once(" (")
        .map(|(_, s)| s.trim_end_matches(')'))
        .unwrap_or(name);
    let part = part
        .split_once("- ")
        .filter(|(p, _)| p.parse::<u32>().is_ok())
        .map_or(part, |(_, n)| n);
    part.replace("Realtek(R) Audio", "Realtek")
        .replace("Wireless Gaming Headset", "")
        .replace("Virtual Audio Cable", "Virtual Cable")
        .trim()
        .to_owned()
}
fn tab(ui: &mut Ui, sel: bool, text: &str, w: f32) -> bool {
    let t = theme::t(ui);
    let (r, res) = ui.allocate_exact_size(egui::vec2(w, 27.), egui::Sense::click());
    let fill = if sel {
        t.sel
    } else if res.hovered() {
        t.hover
    } else {
        t.panel
    };
    let fg = if sel { t.seltext } else { t.text };
    let p = ui.painter();
    p.rect_filled(r, 4., fill);
    p.circle_stroke(
        r.left_center() + egui::vec2(13., 0.),
        5.,
        (1., if sel { fg } else { t.ctl }),
    );
    if sel {
        p.circle_filled(r.left_center() + egui::vec2(13., 0.), 3., fg);
    }
    let layout = p.layout_no_wrap(text.into(), egui::FontId::proportional(13.), fg);
    let pos = r.left_center() + egui::vec2(26., -layout.size().y * 0.5);
    p.with_clip_rect(r.shrink(2.)).galley(pos, layout, fg);
    res.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, sel, text));
    res.on_hover_text(text).clicked()
}
pub struct App {
    state: State,
    page: usize,
    settings: Settings,
    snap: Snapshot,
    dirty: Option<Instant>,
    status: String,
    until: Instant,
    exit: bool,
    filter: usize,
    open: Vec<String>,
    drag: Option<(String, Vec<Row>)>,
    clip: eq::Clip,
    player: eq::Player,
    scene_name: String,
    scene: Option<Scene>,
    undo: Option<(Instant, Scene)>,
    audio: Option<std::thread::JoinHandle<()>>,
    icons: icons::Cache,
    layout: Option<(usize, usize)>,
    pin: bool,
    anchor: tray::Anchor,
    caption: Option<(isize, bool, egui::Color32)>,
    query: String,
    history: std::collections::VecDeque<f32>,
    history_output: String,
    sampled: Instant,
}
impl App {
    pub fn start(hidden: bool) -> (State, std::thread::JoinHandle<()>) {
        let settings = Settings::load();
        RUSSIAN.store(settings.russian, Ordering::Relaxed);
        let (wake, wait) = std::sync::mpsc::channel();
        let (tx, rx) = std::sync::mpsc::channel();
        let state = Arc::new(Mutex::new(Shared {
            settings: settings.clone(),
            last: settings.last.clone(),
            ctx: Default::default(),
            snap: Default::default(),
            tx,
            visible: !hidden,
            wake: hidden.then_some(wake),
            hwnd: 0,
            tray_area: None,
            tray: 0,
            has_icon: false,
            hotkeys: [false; 7],
            mute_fallback: false,
            events: vec![],
            pending: None,
        }));
        let a = state.clone();
        let audio = std::thread::spawn(move || audio::worker(a, rx));
        let t = state.clone();
        std::thread::spawn(move || {
            tray::run(t.clone());
            tray::show(&t, true)
        });

        if hidden {
            if wait.recv_timeout(Duration::from_secs(12)).is_err() {
                if state.lock().unwrap().has_icon {
                    let _ = wait.recv();
                } else {
                    tray::show(&state, true);
                }
            }
            if state
                .lock()
                .unwrap()
                .events
                .iter()
                .any(|e| matches!(e, Event::Quit))
            {
                std::process::exit(0)
            }
        }
        (state, audio)
    }
    pub fn new(
        cc: &eframe::CreationContext,
        state: State,
        audio: std::thread::JoinHandle<()>,
    ) -> Self {
        let settings = {
            let mut s = state.lock().unwrap();
            s.ctx = cc.egui_ctx.clone();
            s.settings.clone()
        };
        theme::setup(&cc.egui_ctx);

        theme::palette(&cc.egui_ctx, settings.instrument);
        cc.egui_ctx.set_theme(if settings.dark {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        });
        Self {
            state,
            page: 0,
            settings,
            snap: Default::default(),
            dirty: None,
            status: String::new(),
            until: Instant::now(),
            exit: false,
            filter: 0,
            open: vec![],
            drag: None,
            clip: eq::Clip::demo(),
            player: Default::default(),
            scene_name: String::new(),
            scene: None,
            undo: None,
            audio: Some(audio),
            icons: icons::Cache::new(cc.egui_ctx.clone()),
            layout: None,
            pin: false,
            anchor: Default::default(),
            caption: None,
            query: String::new(),
            history: Default::default(),
            history_output: String::new(),
            sampled: Instant::now(),
        }
    }
    fn note(&mut self, s: impl Into<String>) {
        self.status = s.into();
        self.until = Instant::now() + Duration::from_secs(5)
    }
    fn changed(&mut self) {
        self.dirty = Some(Instant::now());
        self.state.lock().unwrap().settings = self.settings.clone()
    }
    fn save(&mut self) {
        self.settings.last = self.state.lock().unwrap().last.clone();
        if self.settings.save().is_err() {
            self.note(tr!(
                "Could not save settings",
                "Не удалось сохранить настройки"
            ))
        }
        self.dirty = None
    }
    fn write(&self, v: Writes) {
        self.state
            .lock()
            .unwrap()
            .send(Command::Write(self.snap.output.clone(), v))
    }
    fn switch(&mut self, id: String, input: bool) {
        self.state.lock().unwrap().switch(id, input);
        self.note(tr!("Switching…", "Переключение…"))
    }
    fn header(&mut self, ui: &mut Ui) {
        let t = theme::t(ui);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.;
            ui.spacing_mut().button_padding = egui::vec2(4., 2.);
            for (i, label) in [
                tr!("Mixer", "Микшер"),
                tr!("Outputs", "Выходы"),
                tr!("Equalizer", "Эквалайзер"),
                tr!("Settings", "Настройки"),
            ]
            .iter()
            .enumerate()
            {
                let current = self.page == i;
                let glyph = ["\u{e8fd}", "\u{e7f5}", "\u{e9d9}", "\u{e713}"][i];
                let b = ui
                    .add(
                        Button::new(RichText::new(glyph).font(symbol(16.)).color(if current {
                            t.text
                        } else {
                            t.weak
                        }))
                        .frame(false)
                        .min_size(egui::vec2(34., 29.)),
                    )
                    .on_hover_text(*label);
                b.widget_info(|| {
                    egui::WidgetInfo::selected(egui::Role::Tab, true, current, *label)
                });
                if current {
                    let p = b.rect.center_bottom() - egui::vec2(0., 2.);
                    ui.painter().rect_filled(
                        egui::Rect::from_center_size(p, egui::vec2(15., 2.5)),
                        2.,
                        theme::accent(ui),
                    );
                }
                if b.clicked() {
                    self.page = i;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.;
                ui.spacing_mut().button_padding.x = 6.;
                let icon = self.state.lock().unwrap().has_icon;
                if ui
                    .add(
                        Button::new(RichText::new("\u{e896}").font(symbol(14.)))
                            .min_size(egui::vec2(28., 27.)),
                    )
                    .on_hover_text(if icon {
                        tr!("To tray", "В трей")
                    } else {
                        tr!("Minimize", "Свернуть")
                    })
                    .clicked()
                {
                    if icon {
                        tray::show(&self.state, false)
                    } else {
                        ui.ctx()
                            .send_viewport_cmd(egui::ViewportCommand::Minimized(true))
                    }
                }
                if ui
                    .add(
                        Button::new(RichText::new("\u{e718}").font(symbol(14.)))
                            .min_size(egui::vec2(26., 24.))
                            .selected(self.pin),
                    )
                    .on_hover_text(tr!("Always on top", "Поверх окон"))
                    .clicked()
                {
                    self.pin = !self.pin;
                    ui.ctx()
                        .send_viewport_cmd(egui::ViewportCommand::WindowLevel(if self.pin {
                            egui::WindowLevel::AlwaysOnTop
                        } else {
                            egui::WindowLevel::Normal
                        }));
                }
                if self.page == 0 {
                    if !self.query.is_empty() && ui.small_button("×").clicked() {
                        self.query.clear();
                    }
                    let w = (ui.available_width() - 18.).clamp(70., 196.);
                    let field = ui.add(
                        egui::TextEdit::singleline(&mut self.query)
                            .desired_width(w)
                            .margin(egui::Margin::symmetric(7, 4))
                            .hint_text(tr!("Search apps or PID", "Название или PID")),
                    );
                    if ui.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::F)) {
                        field.request_focus();
                    }
                    if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        self.query.clear();
                    }
                } else {
                    ui.label(
                        RichText::new(
                            [
                                tr!("Mixer", "Микшер"),
                                tr!("Outputs", "Выходы"),
                                tr!("Equalizer", "Эквалайзер"),
                                tr!("Settings", "Настройки"),
                            ][self.page],
                        )
                        .font(theme::semibold(13.)),
                    );
                }
            });
        });
        if !self.snap.error.is_empty() {
            ui.colored_label(theme::t(ui).amber, &self.snap.error);
        }
        if self.until > Instant::now() && self.page != 0 {
            ui.label(RichText::new(&self.status).strong());
        }
    }

    fn overview(&mut self, ui: &mut Ui, snap: &Snapshot) {
        let now = Instant::now();
        let peak = snap.master.as_ref().map(|m| m.peak.clamp(0., 1.));
        if self.history_output != snap.output
            || now.duration_since(self.sampled) > Duration::from_secs(1)
        {
            self.history.clear();
            self.history_output.clone_from(&snap.output);
        }
        if self.history.is_empty() || now.duration_since(self.sampled) >= Duration::from_millis(100)
        {
            self.sampled = now;
            if self.history.len() >= 80 {
                self.history.pop_front();
            }
            self.history.push_back(peak.unwrap_or_default());
        }
        let t = theme::t(ui);
        let (r, response) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 54.), egui::Sense::hover());
        response.on_hover_text(tr!(
            "Output peak over 8 seconds · active and muted audio sessions",
            "Пик выхода за 8 секунд · активные и заглушённые аудиосессии"
        ));
        let p = ui.painter();
        p.rect_filled(r, 7., t.panel);
        p.rect_stroke(r, 7., (1., t.line), egui::StrokeKind::Inside);
        let a = r.left() + r.width() * 0.46;
        let b = r.left() + r.width() * 0.73;
        for x in [a, b] {
            p.vline(x, r.y_range(), (1., t.line));
        }
        let colors = if self.settings.dark {
            [0x46cff4, 0x9b8cff, 0xff7aa8]
        } else {
            [0x0a8bbd, 0x6a52ec, 0xd6336c]
        };
        let active = snap.rows.iter().filter(|s| s.active).count();
        let muted = snap.rows.iter().filter(|s| s.mute).count();
        for (i, (x, label, value)) in [
            (
                r.left(),
                tr!("Peak", "Пик сигнала"),
                peak.map_or_else(|| "—".into(), |v| format!("{:.0}%", 100. * v)),
            ),
            (
                a,
                tr!("Active", "Активны"),
                format!("{active} / {}", snap.rows.len()),
            ),
            (b, tr!("Muted", "Без звука"), muted.to_string()),
        ]
        .into_iter()
        .enumerate()
        {
            let c = colors[i];
            let color = egui::Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8);
            p.circle_filled(egui::pos2(x + 12., r.top() + 14.), 3., color);
            p.text(
                egui::pos2(x + 20., r.top() + 14.),
                egui::Align2::LEFT_CENTER,
                label,
                egui::FontId::proportional(12.),
                t.weak,
            );
            p.text(
                egui::pos2(x + 9., r.top() + 35.),
                egui::Align2::LEFT_CENTER,
                value,
                egui::FontId::proportional(20.),
                t.text,
            );
            if i == 0 {
                let w = a - x - 75.;
                let mut points = Vec::with_capacity(self.history.len());
                for (j, v) in self.history.iter().rev().enumerate().rev() {
                    points.push(egui::pos2(
                        a - 10. - j as f32 * w / 79.,
                        r.bottom() - 9. - 23. * v.sqrt(),
                    ));
                }
                if points.len() > 1 {
                    let mut mesh = egui::Mesh::default();
                    for (index, point) in points.iter().enumerate() {
                        let top = mesh.vertices.len() as u32;
                        mesh.colored_vertex(*point, color.gamma_multiply(0.20));
                        mesh.colored_vertex(
                            egui::pos2(point.x, r.bottom() - 2.),
                            egui::Color32::TRANSPARENT,
                        );
                        if index > 0 {
                            mesh.add_triangle(top - 2, top - 1, top);
                            mesh.add_triangle(top - 1, top + 1, top);
                        }
                    }
                    p.add(egui::Shape::mesh(mesh));
                    p.add(egui::Shape::line(points, (1.35, color)));
                }
            }
        }
    }
    fn level(&mut self, ui: &mut Ui, key: &str, name: &str, rows: &[Row], group: bool) {
        if rows.is_empty() {
            return;
        }
        let mut value = rows.iter().map(|r| r.level).max().unwrap_or(0);
        let mute = rows.iter().all(|r| r.mute);
        let mixed = !mute && rows.iter().any(|r| r.mute);
        let peak = rows.iter().map(|r| r.peak).fold(0., f32::max);
        ui.push_id(key, |ui| {
            ui.horizontal(|ui| {
                let t = theme::t(ui);
                ui.spacing_mut().item_spacing.x = 6.;
                ui.spacing_mut().button_padding = egui::vec2(4., 2.);
                ui.set_min_height(24.);
                let (r, _) = ui.allocate_exact_size(Vec2::splat(18.), egui::Sense::hover());
                let glyph = if key == "master" {
                    "\u{e767}"
                } else if group {
                    "\u{e71d}"
                } else {
                    "\u{e8a7}"
                };
                if group && let Some(texture) = self.icons.texture(ui, key) {
                    ui.painter().image(
                        texture,
                        r,
                        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                        egui::Color32::WHITE,
                    );
                } else {
                    ui.painter().text(
                        r.center(),
                        egui::Align2::CENTER_CENTER,
                        glyph,
                        symbol(16.),
                        t.weak,
                    );
                }
                let w = (ui.available_width() * 0.26).clamp(78., 123.);
                ui.allocate_ui_with_layout(
                    Vec2::new(w, 24.),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_min_width(w);
                        if group && rows.len() > 1 {
                            let expanded = self.open.iter().any(|k| k == key);
                            if ui
                                .small_button(if expanded { "−" } else { "+" })
                                .on_hover_text(tr!("Show sessions", "Показать сессии"))
                                .clicked()
                            {
                                flip(&mut self.open, key.into())
                            }
                        }
                        let display = if key == "master" {
                            short_name(name)
                        } else if group && rows.len() > 1 {
                            format!("{name} · {}", rows.len())
                        } else {
                            name.to_owned()
                        };
                        ui.add(
                            egui::Label::new(
                                RichText::new(display)
                                    .color(if mute { t.faint } else { t.text })
                                    .size(12.5),
                            )
                            .truncate(),
                        )
                        .on_hover_text(name);
                    },
                );
                ui.spacing_mut().slider_width =
                    (ui.available_width() - if group { 95. } else { 68. }).max(48.);
                let resp = ui
                    .scope(|ui| {
                        ui.spacing_mut().interact_size.y = 18.;
                        let v = ui.visuals_mut();
                        v.selection.bg_fill = if mute {
                            t.ctl
                        } else if v.dark_mode {
                            egui::Color32::from_gray(181)
                        } else {
                            egui::Color32::from_gray(96)
                        };
                        v.widgets.inactive.bg_fill = t.btn;

                        v.widgets.inactive.bg_stroke = egui::Stroke::new(1., t.ctl);
                        v.widgets.inactive.corner_radius = egui::CornerRadius::same(9);
                        ui.add(
                            Slider::new(&mut value, 0..=100)
                                .show_value(false)
                                .handle_shape(egui::style::HandleShape::Circle)
                                .trailing_fill(true)
                                .text(""),
                        )
                    })
                    .inner;
                let wheel = if resp.hovered() {
                    ui.input_mut(|i| {
                        let delta = i
                            .raw
                            .events
                            .iter()
                            .filter_map(|e| match e {
                                egui::Event::MouseWheel { delta, .. } => Some(delta.y),
                                _ => None,
                            })
                            .sum::<f32>();
                        i.smooth_scroll_delta.y = 0.;
                        delta
                    })
                } else {
                    0.
                };
                if wheel != 0. {
                    let step = if ui.input(|i| i.modifiers.shift) {
                        1
                    } else {
                        self.settings.step
                    };
                    value =
                        (value as i32 + step as i32 * wheel.signum() as i32).clamp(0, 100) as u8;
                }
                if resp.drag_started() {
                    self.drag = Some((key.into(), rows.to_vec()))
                }
                if resp.changed() || wheel != 0. {
                    let orig = self
                        .drag
                        .as_ref()
                        .filter(|(k, _)| k == key)
                        .map(|(_, r)| r.as_slice())
                        .unwrap_or(rows);
                    let targets =
                        zinc::scale(&orig.iter().map(|r| r.level).collect::<Vec<_>>(), value);
                    self.write(
                        orig.iter()
                            .zip(targets)
                            .map(|(r, t)| (r.id.clone(), Some(t), None))
                            .collect(),
                    );
                }
                if resp.drag_stopped() {
                    self.drag = None
                }
                let track = resp.rect;
                ui.painter()
                    .hline(track.x_range(), track.bottom(), (2., theme::t(ui).track));
                let x = track.left() + peak.sqrt().clamp(0., 1.) * track.width();
                if !mute && peak > 0.0001 {
                    ui.painter()
                        .hline(track.left()..=x, track.bottom(), (2., theme::t(ui).load));
                }

                ui.monospace(format!("{value:>3}%"));
                let glyph = if mute {
                    "\u{e74f}"
                } else if mixed {
                    "\u{e993}"
                } else {
                    "\u{e767}"
                };
                let label = if mute {
                    tr!("Unmute", "Включить звук")
                } else if mixed {
                    tr!("Partially muted", "Частично заглушено")
                } else {
                    tr!("Mute", "Заглушить")
                };
                let response = ui
                    .add_sized(
                        [25., 24.],
                        Button::new(RichText::new(glyph).font(symbol(15.)).color(if mute {
                            t.red
                        } else {
                            t.text
                        }))
                        .frame(mute),
                    )
                    .on_hover_text(label);
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
                if response.clicked() {
                    self.write(
                        rows.iter()
                            .map(|r| (r.id.clone(), None, Some(!mute)))
                            .collect(),
                    )
                }
                if group {
                    ui.visuals_mut().widgets.inactive.bg_stroke = egui::Stroke::NONE;
                    ui.visuals_mut().widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
                    ui.menu_button("•••", |ui| {
                        if ui
                            .button(if self.settings.pinned.contains(&key.to_string()) {
                                tr!("Unpin", "Открепить")
                            } else {
                                tr!("Pin", "Закрепить")
                            })
                            .clicked()
                        {
                            flip(&mut self.settings.pinned, key.into());
                            self.changed();
                            ui.close()
                        }
                        if ui
                            .button(if self.filter == 2 {
                                tr!("Restore", "Вернуть в список")
                            } else {
                                tr!("Hide", "Скрыть")
                            })
                            .clicked()
                        {
                            flip(&mut self.settings.hidden, key.into());
                            self.changed();
                            ui.close()
                        }
                        if rows.len() > 1
                            && ui.button(tr!("Match levels", "Выровнять уровни")).clicked()
                        {
                            self.write(
                                rows.iter()
                                    .map(|r| (r.id.clone(), Some(value), None))
                                    .collect(),
                            );
                            ui.close()
                        }
                    });
                }
            });
        });
    }
    fn fit(&mut self, ui: &Ui, count: usize) {
        let key = (self.page, count);
        if self.layout == Some(key) {
            return;
        }
        self.layout = Some(key);
        let target = match self.page {
            0 => 227. + count.clamp(1, 14) as f32 * 27.,
            1 => 232. + count as f32 * 31.,
            2 => 565.,
            _ => 498.,
        };
        let size = ui
            .ctx()
            .input(|i| i.viewport().inner_rect.map(|r| r.size()));
        if let Some(size) = size {
            let cap = ui
                .ctx()
                .input(|i| i.viewport().monitor_size.map_or(780., |m| m.y * 0.86));
            let height = target.min(cap).max(250.);
            if (size.y - height).abs() > 1. {
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
                        size.x, height,
                    )));
            }
        }
    }
    fn mixer(&mut self, ui: &mut Ui) {
        let snap = self.snap.clone();
        self.overview(ui, &snap);
        ui.spacing_mut().item_spacing.y = 2.;
        let mut dev = snap.devices.clone();
        dev.sort_by_key(|d| (!self.settings.favorites.contains(&d.id), d.name.clone()));
        if dev
            .iter()
            .position(|d| d.id == snap.output)
            .is_some_and(|i| i >= 3)
        {
            let i = dev.iter().position(|d| d.id == snap.output).unwrap();
            dev.swap(2, i)
        }
        let n = dev.len().clamp(1, 3);
        let w =
            (ui.available_width() - 33. - (n - 1) as f32 * ui.spacing().item_spacing.x) / n as f32;
        ui.horizontal(|ui| {
            for d in dev.iter().take(3) {
                let short = short_name(&d.name);
                let t = theme::t(ui);
                let active = d.id == snap.output;
                let b = Button::new(
                    RichText::new(short)
                        .font(theme::semibold(12.5))
                        .color(if active { t.seltext } else { t.weak }),
                )
                .selected(active)
                .stroke((1., if active { t.ctl } else { t.line }))
                .truncate();
                if ui.add_sized([w, 25.], b).on_hover_text(&d.name).clicked() {
                    self.switch(d.id.clone(), false)
                }
            }
            if ui
                .add_sized(
                    [26., 25.],
                    Button::new(RichText::new("\u{e8ab}").font(symbol(14.))),
                )
                .on_hover_text(tr!("Previous output", "Предыдущий выход"))
                .clicked()
            {
                self.state.lock().unwrap().toggle()
            }
        });
        if let Some(row) = &snap.master {
            self.level(ui, "master", &row.name, std::slice::from_ref(row), false)
        }
        ui.add_space(3.);
        let t = theme::t(ui);
        egui::Frame::new()
            .fill(t.panel)
            .stroke((1., t.line))
            .corner_radius(7)
            .inner_margin(5)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.;
                    ui.spacing_mut().button_padding = egui::vec2(5., 1.);
                    ui.label(RichText::new(tr!("Apps", "Приложения")).font(theme::semibold(13.)));
                    ui.add_space(4.);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        for (i, t) in [
                            tr!("All", "Все"),
                            tr!("Active", "Активны"),
                            tr!("Hidden", "Скрытые"),
                        ]
                        .iter()
                        .enumerate()
                        .rev()
                        {
                            ui.selectable_value(&mut self.filter, i, *t);
                        }
                    });
                });
                let query = self.query.trim().to_lowercase();
                ui.separator();
                let mut groups: BTreeMap<String, Vec<Row>> = BTreeMap::new();
                for r in snap.rows {
                    groups.entry(r.key.clone()).or_default().push(r);
                }
                let mut groups = groups
                    .into_iter()
                    .filter(|(k, rs)| {
                        matches_query(rs, &query)
                            && self.settings.hidden.contains(k) == (self.filter == 2)
                            && (self.filter != 1 || rs.iter().any(|r| r.active))
                    })
                    .collect::<Vec<_>>();
                groups.sort_by_key(|(k, r)| {
                    (!self.settings.pinned.contains(k), r[0].name.to_lowercase())
                });
                let count = groups
                    .iter()
                    .map(|(key, rs)| {
                        1 + if self.open.contains(key) && rs.len() > 1 {
                            rs.len()
                        } else {
                            0
                        }
                    })
                    .sum::<usize>();
                if query.is_empty() {
                    self.fit(ui, count);
                }
                egui::ScrollArea::vertical()
                    .id_salt("sessions")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if groups.is_empty() {
                            ui.label(tr!(
                                "No matching sessions on this output",
                                "Нет подходящих сессий на этом выходе"
                            ));
                        }
                        for (k, rows) in groups {
                            let row_rect = egui::Rect::from_min_size(
                                ui.cursor().min,
                                egui::vec2(ui.available_width(), 25.),
                            );
                            if ui.rect_contains_pointer(row_rect) {
                                ui.painter().rect_filled(row_rect, 4., t.hover);
                            }
                            ui.add_space(1.);
                            let label = if k == rows[0].id && rows[0].pid > 0 {
                                format!("{}  ·  PID {}", rows[0].name, rows[0].pid)
                            } else {
                                rows[0].name.clone()
                            };
                            self.level(ui, &k, &label, &rows, true);
                            if rows.len() > 1 && self.open.contains(&k) {
                                ui.indent(&k, |ui| {
                                    for (i, r) in rows.iter().enumerate() {
                                        self.level(
                                            ui,
                                            &r.id,
                                            &tr_fmt!(
                                                "Session {}   ·   PID {}",
                                                "Сессия {}   ·   PID {}",
                                                i + 1,
                                                r.pid
                                            ),
                                            std::slice::from_ref(r),
                                            false,
                                        )
                                    }
                                });
                            }
                        }
                    });
            });
    }
    fn devices(&mut self, ui: &mut Ui) {
        tag(ui, tr!("PLAYBACK", "ВОСПРОИЗВЕДЕНИЕ"));
        for d in self.snap.devices.clone() {
            ui.horizontal(|ui| {
                if ui
                    .selectable_label(
                        self.settings.favorites.contains(&d.id),
                        if self.settings.favorites.contains(&d.id) {
                            "★"
                        } else {
                            "☆"
                        },
                    )
                    .on_hover_text(tr!("Favorite", "Избранное"))
                    .clicked()
                {
                    flip(&mut self.settings.favorites, d.id.clone());
                    self.changed()
                }
                if tab(
                    ui,
                    d.id == self.snap.output,
                    &d.name,
                    ui.available_width() - 1.,
                ) {
                    self.switch(d.id, false)
                }
            });
        }
        if let Some(comm) = self.snap.devices.iter().find(|d| d.id == self.snap.comm) {
            ui.weak(tr_fmt!("Communications  ·  {}", "Связь  ·  {}", comm.name));
        }
        if ui
            .checkbox(
                &mut self.settings.comm,
                tr!(
                    "Also switch the communications device",
                    "Менять также устройство связи"
                ),
            )
            .changed()
        {
            self.changed()
        }
        ui.separator();
        tag(ui, tr!("MICROPHONE", "МИКРОФОН"));
        for d in self.snap.inputs.clone() {
            if tab(ui, d.id == self.snap.input, &d.name, ui.available_width()) {
                self.switch(d.id, true)
            }
        }
        ui.separator();
        ui.label(tr!("Click a device to switch immediately. Apps assigned to a specific output may continue using it.", "Нажатие сразу меняет устройство Windows. Приложения с закреплённым выходом могут продолжить играть на нём."));
        if ui.button(tr!("Windows sound", "Звук Windows")).clicked() {
            unsafe {
                windows::Win32::UI::Shell::ShellExecuteW(
                    None,
                    w!("open"),
                    w!("ms-settings:sound"),
                    PCWSTR::null(),
                    PCWSTR::null(),
                    SW_SHOW,
                );
            }
        }
    }
    fn eq(&mut self, ui: &mut Ui) {
        let id = self.snap.output.clone();
        let mut p = self.settings.profiles.get(&id).cloned().unwrap_or_default();
        if std::env::var("ZINC_UI_TEST").as_deref() == Ok("docs") {
            p = eq::Profile::named(3)
        }
        let old = p.clone();
        tag(ui, self.snap.name());
        ui.horizontal_wrapped(|ui| {
            for (i, (n, _)) in eq::bank().iter().enumerate() {
                if ui.selectable_label(p.name() == *n, *n).clicked() {
                    p = eq::Profile::named(i)
                }
            }
        });
        panel(ui, |ui| {
            let w = ui.available_width() / 10.;
            ui.spacing_mut().item_spacing.x = 0.;
            ui.horizontal_top(|ui| {
                for (i, f) in eq::FREQ.iter().enumerate() {
                    ui.allocate_ui_with_layout(
                        Vec2::new(w, 180.),
                        egui::Layout::top_down(egui::Align::Center),
                        |ui| {
                            ui.set_min_width(w);
                            ui.spacing_mut().slider_width = 138.;
                            ui.spacing_mut().interact_size.y = 22.;
                            ui.small(format!("{:+}", p.bands[i]));
                            let r = ui
                                .horizontal(|ui| {
                                    ui.add_space((w - 22.) / 2.);
                                    ui.add(
                                        Slider::new(&mut p.bands[i], -12.0..=12.0)
                                            .vertical()
                                            .step_by(0.5)
                                            .show_value(false),
                                    )
                                })
                                .inner;
                            if r.double_clicked() {
                                p.bands[i] = 0.
                            }
                            ui.small(if *f >= 1000 {
                                format!("{}k", f / 1000)
                            } else {
                                f.to_string()
                            });
                        },
                    );
                }
            });
        });
        ui.horizontal(|ui| {
            ui.checkbox(&mut p.bypass, tr!("Bypass EQ", "Без EQ"));
            ui.label(tr_fmt!(
                "{}   ·   preamp {:.1} dB",
                "{}   ·   предусиление {:.1} дБ",
                p.name(),
                p.pre()
            ));
        });
        if old != p {
            self.settings.profiles.insert(id, p.clone());
            self.changed()
        }
        ui.separator();
        tag(ui, tr!("PREVIEW", "ПРЕДПРОСЛУШИВАНИЕ"));
        ui.label(if self.clip.name.is_empty() {
            tr!("Demo • 6 seconds", "Демо • 6 секунд")
        } else {
            &self.clip.name
        });
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr!("Play", "Слушать")).clicked() && !self.player.play(&self.clip, &p)
            {
                self.note(tr!("Playback failed", "Ошибка воспроизведения"))
            }
            if ui.button(tr!("Stop", "Стоп")).clicked() {
                self.player.stop()
            }
            if ui.button(tr!("Open WAV", "Открыть WAV")).clicked() {
                let h = self.state.lock().unwrap().hwnd;
                if let Some(path) = eq::pick(h) {
                    match eq::Clip::load(path) {
                        Ok(c) => {
                            self.player.stop();
                            self.clip = c
                        }
                        Err(m) => self.note(m),
                    }
                }
            }
            if ui.button(tr!("Demo", "Демо")).clicked() {
                self.player.stop();
                self.clip = eq::Clip::demo()
            }
        });
        ui.weak(tr!("Preview the first 15 seconds of a 16-bit PCM WAV. Click Play again after adjusting the bands. Each output keeps its own profile.", "Первые 15 секунд WAV PCM 16 бит. Нажмите «Слушать» после изменения полос. Профиль запоминается для каждого выхода."));
        ui.separator();
        if ui
            .checkbox(
                &mut self.settings.auto_eq,
                tr!(
                    "Update Zinc-EQ.txt when the output or settings change",
                    "Обновлять Zinc-EQ.txt при смене выхода и настроек"
                ),
            )
            .changed()
        {
            self.changed();
            self.state.lock().unwrap().send(Command::Refresh)
        }
        if self.settings.apo_dir.is_some() {
            ui.weak(tr!("Zinc profile linked. Enable this output in Equalizer APO Device Selector. Changes are saved for this output.","Профиль Zinc подключён. Выход должен быть включён в Device Selector Equalizer APO. Изменения сохраняются для этого выхода."));
            return;
        }
        if ui
            .button(tr!("Export for Equalizer APO", "Экспорт для Equalizer APO"))
            .clicked()
        {
            match p.export() {
                Ok(path) => {
                    ui.ctx().copy_text(path.display().to_string());
                    self.note(tr!(
                        "Copied the path to Zinc-EQ.txt",
                        "Путь к Zinc-EQ.txt скопирован"
                    ))
                }
                Err(_) => self.note(tr!(
                    "Could not write the EQ file",
                    "Не удалось записать файл EQ"
                )),
            }
        }
        ui.weak(tr!("The built-in EQ affects previews only. For system audio, include Zinc-EQ.txt in Equalizer APO. Export updates one shared file.", "Встроенный EQ действует на предпрослушивание. Для всего звука нужен Equalizer APO с подключённым файлом Zinc-EQ.txt. Экспорт обновляет один общий файл."));
    }
    fn capture(&self, name: String) -> Scene {
        let mut levels = BTreeMap::new();
        for r in &self.snap.rows {
            let v = levels.entry(r.key.clone()).or_insert((0, true));
            v.0 = v.0.max(r.level);
            v.1 &= r.mute;
        }
        Scene {
            name,
            levels,
            output: self.snap.output.clone(),
            input: if self.settings.include_input {
                self.snap.input.clone()
            } else {
                String::new()
            },
            eq: self
                .settings
                .profiles
                .get(&self.snap.output)
                .cloned()
                .unwrap_or_default(),
        }
    }
    fn apply(&mut self, scene: Scene) {
        if !self.snap.devices.iter().any(|d| d.id == scene.output) {
            self.note(tr!("Scene output disconnected", "Выход сцены отключён"));
            return;
        }
        if self.snap.output != scene.output {
            self.switch(scene.output.clone(), false);
            self.scene = Some(scene);
            return;
        }
        let mut items = vec![];
        let mut skipped = 0;
        for (k, (v, mute)) in &scene.levels {
            let rows = self
                .snap
                .rows
                .iter()
                .filter(|r| &r.key == k)
                .collect::<Vec<_>>();
            if rows.is_empty() {
                skipped += 1;
                continue;
            }
            let values = zinc::scale(&rows.iter().map(|r| r.level).collect::<Vec<_>>(), *v);
            for (r, t) in rows.iter().zip(values) {
                items.push((r.id.clone(), Some(t), Some(*mute)))
            }
        }
        self.write(items);
        self.settings.profiles.insert(scene.output, scene.eq);
        self.changed();
        if !scene.input.is_empty() && self.snap.input != scene.input {
            self.switch(scene.input, true)
        }
        self.note(tr_fmt!(
            "Scene “{}”   ·   apps skipped: {skipped}",
            "Сцена «{}»   ·   пропущено приложений: {skipped}",
            scene.name
        ))
    }
    fn options(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            tag(ui, tr!("LANGUAGE", "ЯЗЫК"));
            for (ru, label) in [(false, "English"), (true, "Русский")] {
                if ui
                    .selectable_value(&mut self.settings.russian, ru, label)
                    .changed()
                {
                    RUSSIAN.store(ru, Ordering::Relaxed);
                    self.changed();
                    self.save();
                    self.state.lock().unwrap().send(Command::Refresh);
                    ui.ctx().request_repaint();
                }
            }
        });
        ui.separator();
        tag(ui, tr!("SCENES", "СЦЕНЫ"));
        ui.weak(tr!("Save the output, app levels, group mute and EQ profile. Master volume stays unchanged.", "Сохраняются текущий выход, уровни приложений, групповой mute и профиль EQ. Общая громкость не меняется."));
        if ui
            .checkbox(
                &mut self.settings.include_input,
                tr!(
                    "Include microphone in new scenes",
                    "Включать микрофон в новые сцены"
                ),
            )
            .changed()
        {
            self.changed()
        }
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.scene_name)
                    .hint_text(tr!("Scene name", "Название сцены"))
                    .desired_width(ui.available_width() - 113.)
                    .char_limit(32),
            );
            if ui
                .add_enabled(
                    !self.scene_name.trim().is_empty() && !self.snap.output.is_empty(),
                    Button::new(tr!("Save", "Сохранить")),
                )
                .clicked()
            {
                let s = self.capture(self.scene_name.trim().into());
                if self.settings.scenes.iter().any(|x| x.name == s.name) {
                    self.note(tr!("This name is already in use", "Такое имя уже есть"))
                } else {
                    self.settings.scenes.push(s);
                    self.scene_name.clear();
                    self.changed()
                }
            }
        });
        for (i, s) in self.settings.scenes.clone().into_iter().enumerate() {
            let mut remove = false;
            ui.horizontal(|ui| {
                if ui
                    .button(&s.name)
                    .on_hover_text(tr!("Apply scene", "Применить сцену"))
                    .clicked()
                {
                    self.undo =
                        Some((Instant::now(), self.capture(tr!("Cancel", "Отмена").into())));
                    self.apply(s)
                }
                if ui.small_button(tr!("Delete", "Удалить")).clicked() {
                    remove = true
                }
            });
            if remove {
                self.settings.scenes.remove(i);
                self.changed();
                break;
            }
        }
        if let Some((t, s)) = self.undo.clone()
            && t.elapsed().as_secs() < 10
            && ui.button(tr!("Undo scene", "Отменить сцену")).clicked()
        {
            self.undo = None;
            self.apply(s)
        }
        ui.separator();
        ui.horizontal(|ui| {
            tag(ui, tr!("TRAY & SHORTCUTS", "ТРЕЙ И КЛАВИШИ"));
            if ui
                .small_button(tr!("Test notification", "Проверить уведомление"))
                .clicked()
            {
                tray::post(self.state.lock().unwrap().tray, WM_APP + 4);
            }
        });
        let mut wheel_enabled = !self.settings.disable_tray_wheel;
        if ui
            .checkbox(
                &mut wheel_enabled,
                tr!(
                    "Scroll over the tray icon to adjust volume",
                    "Колесо над значком в трее меняет громкость"
                ),
            )
            .changed()
        {
            self.settings.disable_tray_wheel = !wheel_enabled;
            self.changed();
        }
        if ui
            .checkbox(
                &mut self.settings.swap,
                tr!(
                    "Left-click switches output, middle-click opens the mixer",
                    "ЛКМ меняет выход, средняя открывает панель"
                ),
            )
            .changed()
        {
            self.changed()
        }
        if ui
            .checkbox(
                &mut self.settings.hotkeys,
                tr!("Global shortcuts", "Глобальные сочетания"),
            )
            .changed()
        {
            self.changed();
            let h = self.state.lock().unwrap().tray;
            tray::post(h, WM_APP + 3)
        }
        if !self.state.lock().unwrap().has_icon {
            ui.weak(tr!(
                "Tray unavailable. Zinc will retry automatically.",
                "Трей недоступен. Используйте сочетания клавиш. Zinc повторит подключение."
            ));
        }
        if self.settings.hotkeys {
            let (keys, backup) = {
                let s = self.state.lock().unwrap();
                (s.hotkeys, s.mute_fallback)
            };
            ui.horizontal_wrapped(|ui| {
                for (i, (key, action)) in [
                    ("Z", tr!("Mixer", "Микшер")),
                    ("X", tr!("Output", "Выход")),
                    (if backup { "F9" } else { "M" }, tr!("Mute", "Звук")),
                    ("↑", "+"),
                    ("↓", "−"),
                    ("←", tr!("App −", "Приложение −")),
                    ("→", tr!("App +", "Приложение +")),
                ]
                .iter()
                .enumerate()
                {
                    if keys[i] {
                        ui.weak(format!("Ctrl+Alt+{key}  {action}"));
                    }
                }
            });
        }
        if ui
            .add(Slider::new(&mut self.settings.step, 1..=10).text(tr!("Step, %", "Шаг, %")))
            .changed()
        {
            self.changed()
        }
        ui.horizontal(|ui| {
            tag(ui, tr!("PALETTE", "ПАЛИТРА"));
            if ui
                .selectable_value(&mut self.settings.instrument, false, "Graphite")
                .clicked()
                || ui
                    .selectable_value(&mut self.settings.instrument, true, "Instrument")
                    .clicked()
            {
                theme::palette(ui.ctx(), self.settings.instrument);
                self.changed()
            }
        });
        if ui
            .checkbox(&mut self.settings.dark, tr!("Dark theme", "Тёмная тема"))
            .changed()
        {
            self.changed()
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.weak(concat!("Zinc  ", env!("CARGO_PKG_VERSION")));
            if ui.button(tr!("Quit Zinc", "Выйти из Zinc")).clicked() {
                self.exit = true
            }
        });
    }
    fn events(&mut self, ctx: &egui::Context) {
        let (ev, visible, tray) = {
            let mut s = self.state.lock().unwrap();
            self.snap = s.snap.clone();
            (
                std::mem::take(&mut s.events),
                s.visible,
                if s.has_icon { s.tray } else { 0 },
            )
        };
        for e in ev {
            match e {
                Event::Quit => self.exit = true,
                Event::Message(m) => {
                    self.scene = None;
                    self.note(m)
                }
                Event::Switched(id, input) => {
                    if !input
                        && let Some(s) = self.scene.take()
                        && s.output == id
                    {
                        self.apply(s)
                    } else {
                        self.note(if input {
                            tr!("Microphone switched", "Микрофон переключён").to_string()
                        } else {
                            tr_fmt!("Output  ·  {}", "Выход  ·  {}", self.snap.name())
                        })
                    }
                }
            }
        }
        if self
            .dirty
            .is_some_and(|t| t.elapsed() > Duration::from_millis(450))
        {
            self.save()
        }
        if self.exit {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close)
        } else if ctx.input(|i| i.viewport().close_requested() || i.key_pressed(egui::Key::Escape))
            && tray != 0
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.save();
            tray::show(&self.state, false);
        }
        if visible {
            ctx.request_repaint_after(Duration::from_millis(50))
        }
    }
}
impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if let Ok(h) = frame.window_handle()
            && let RawWindowHandle::Win32(w) = h.as_raw()
        {
            let hwnd = w.hwnd.get();
            let (visible, area) = {
                let mut s = self.state.lock().unwrap();
                s.hwnd = hwnd;
                (s.visible, s.tray_area.take())
            };
            if visible {
                self.anchor.update(HWND(hwnd as _), area);
            }
            let dark = self.settings.dark;
            let bg = match (dark, self.settings.instrument) {
                (true, false) => theme::DARK.bg,
                (false, false) => theme::LIGHT.bg,
                (true, true) => theme::OLD_DARK.bg,
                (false, true) => theme::OLD_LIGHT.bg,
            };
            if self.caption != Some((hwnd, dark, bg)) {
                use windows::Win32::Graphics::Dwm::*;
                let color = u32::from_le_bytes([bg.r(), bg.g(), bg.b(), 0]);
                // Windows 10 ignores the Windows 11 caption color attribute.
                for (attr, val) in [
                    (DWMWA_USE_IMMERSIVE_DARK_MODE, u32::from(dark)),
                    (DWMWA_CAPTION_COLOR, color),
                ] {
                    unsafe {
                        let _ = DwmSetWindowAttribute(
                            HWND(hwnd as _),
                            attr,
                            std::ptr::from_ref(&val).cast(),
                            4,
                        );
                    }
                }
                self.caption = Some((hwnd, dark, bg));
            }
        }
        self.events(ctx);
        if std::env::var_os("ZINC_UI_TEST").is_some() {
            if std::env::var("ZINC_UI_TEST").as_deref() == Ok("docs") {
                if self.history.is_empty() {
                    self.history_output = "Headphones".into();
                    self.history.extend((0..80).map(|k| {
                        let v = k as f32;
                        (v * 0.32).sin().powi(4) * (0.5 + 0.4 * (v * 0.19).cos()) + 0.01
                    }));
                }
                if std::env::var_os("ZINC_NARROW_TEST").is_some() && ctx.cumulative_frame_nr() == 4
                {
                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(404., 387.)));
                }
                let dev = |id: &str| audio::Device {
                    id: id.into(),
                    name: id.into(),
                };
                self.snap = Snapshot {
                    devices: ["Headphones", "Speakers", "HDMI"].map(dev).to_vec(),
                    output: "Headphones".into(),
                    comm: "Headphones".into(),
                    input: "USB".into(),
                    inputs: ["USB", "Microphone"].map(dev).to_vec(),
                    master: Some(Row {
                        name: "Headphones".into(),
                        level: 54,
                        peak: 0.22,
                        ..Default::default()
                    }),
                    rows: [
                        ("Chrome", 48, 0.12),
                        ("Discord", 80, 0.43),
                        ("Discord", 40, 0.),
                        ("Steam", 32, 0.04),
                        ("Explorer", 62, 0.04),
                        ("System", 16, 0.),
                        ("Zinc", 72, 0.24),
                    ]
                    .into_iter()
                    .enumerate()
                    .map(|(i, (name, level, peak))| Row {
                        name: name.into(),
                        key: match name {
                            "System" => "system".into(),
                            "Zinc" => std::env::current_exe()
                                .unwrap_or_default()
                                .display()
                                .to_string(),
                            _ => self
                                .snap
                                .rows
                                .iter()
                                .find(|r| r.name.eq_ignore_ascii_case(name))
                                .map_or_else(
                                    || {
                                        std::env::var(format!("ZINC_DEMO_ICON_{name}"))
                                            .unwrap_or_else(|_| name.into())
                                    },
                                    |r| r.key.clone(),
                                ),
                        },
                        id: i.to_string(),
                        mute: name == "Steam",
                        level,
                        peak,
                        active: peak > 0.,
                        ..Default::default()
                    })
                    .collect(),
                    error: String::new(),
                };
                let logo = crate::logo::rasterize(256);
                if ctx.cumulative_frame_nr() == 3 {
                    let _ = image::save_buffer(
                        "target/logo.png",
                        &logo,
                        256,
                        256,
                        image::ColorType::Rgba8,
                    );
                }
            }
            let frame = ctx.cumulative_frame_nr();
            if frame == 10 {
                let hwnd = self.state.lock().unwrap().hwnd;
                let mut rect = RECT::default();
                unsafe {
                    let _ = GetWindowRect(HWND(hwnd as _), &mut rect);
                }
                let _ = std::fs::write("target/tray-first.txt", format!("{rect:?}"));
            }
            if frame == 14 {
                let state = self.state.clone();
                std::thread::spawn(move || {
                    let (t, h) = {
                        let s = state.lock().unwrap();
                        (s.tray, s.hwnd)
                    };
                    let _ = std::fs::write(
                        "target/tray-check.txt",
                        format!("t={t} h={h} icon={}", state.lock().unwrap().has_icon),
                    );
                    if t == 0 || h == 0 {
                        return;
                    }
                    unsafe {
                        let _ = PostMessageW(Some(HWND(t as _)), WM_HOTKEY, WPARAM(1), LPARAM(0));
                        std::thread::sleep(Duration::from_millis(220));
                        let hidden = !IsWindowVisible(HWND(h as _)).as_bool();
                        let _ = PostMessageW(
                            Some(HWND(t as _)),
                            tray::CALLBACK,
                            WPARAM(1),
                            LPARAM(WM_LBUTTONUP as isize),
                        );
                        std::thread::sleep(Duration::from_millis(220));
                        let shown = IsWindowVisible(HWND(h as _)).as_bool();
                        let mut rect = RECT::default();
                        let _ = GetWindowRect(HWND(h as _), &mut rect);
                        let mut info = windows::Win32::Graphics::Gdi::MONITORINFO {
                            cbSize: std::mem::size_of::<windows::Win32::Graphics::Gdi::MONITORINFO>(
                            ) as _,
                            ..Default::default()
                        };
                        use windows::Win32::Graphics::Gdi::{
                            GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MonitorFromWindow,
                        };
                        let _ = GetMonitorInfoW(
                            MonitorFromWindow(HWND(h as _), MONITOR_DEFAULTTONEAREST),
                            &mut info,
                        );
                        let gap = (
                            info.rcWork.right - rect.right,
                            info.rcWork.bottom - rect.bottom,
                        );
                        let _ = std::fs::write(
                            "target/tray-check.txt",
                            format!(
                                "tray={t} hidden={hidden} restored={shown} gap={gap:?} icon={}",
                                state.lock().unwrap().has_icon
                            ),
                        );
                    }
                });
            }
            if frame >= 65 {
                self.exit = true;
            } else if frame % 15 == 10 {
                let page = self.page;
                ctx.request_screenshot(move |img| {
                    let rgba: Vec<u8> = img.pixels().iter().flat_map(|p| p.to_array()).collect();
                    let _ = image::save_buffer(
                        format!("target/page{page}.png"),
                        &rgba,
                        img.width() as u32,
                        img.height() as u32,
                        image::ColorType::Rgba8,
                    );
                });
            } else if frame.is_multiple_of(15) {
                self.page = frame as usize / 15;
            }
        }
    }
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        if ui.visuals().dark_mode != self.settings.dark {
            ui.ctx().set_theme(if self.settings.dark {
                egui::Theme::Dark
            } else {
                egui::Theme::Light
            });
        }
        let t = theme::t(ui);
        ui.painter().rect_filled(ui.max_rect(), 0., t.bg);
        egui::Frame::new()
            .fill(t.bg)
            .inner_margin(7)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                let mut bar = ui.max_rect();
                bar.set_top(bar.bottom() - 18.);

                ui.painter().hline(bar.x_range(), bar.top(), (1., t.line));
                ui.painter().text(
                    bar.left_center() + egui::vec2(6., 0.),
                    egui::Align2::LEFT_CENTER,
                    if self.page == 0 && self.until > Instant::now() {
                        self.status.chars().take(43).collect::<String>()
                    } else {
                        tr_fmt!(
                            "Outputs: {}    /    Sessions: {}",
                            "Выходы: {}    /    Сессии: {}",
                            self.snap.devices.len(),
                            self.snap.rows.len()
                        )
                    },
                    egui::FontId::proportional(11.5),
                    t.weak,
                );
                ui.painter().text(
                    bar.right_center() - egui::vec2(6., 0.),
                    egui::Align2::RIGHT_CENTER,
                    if self.settings.instrument {
                        "Instrument"
                    } else {
                        "Graphite"
                    },
                    egui::FontId::monospace(11.5),
                    t.weak,
                );
                ui.set_max_height(ui.available_height() - 20.);
                ui.spacing_mut().item_spacing = Vec2::new(5., 3.);
                ui.spacing_mut().button_padding = Vec2::new(7., 3.);
                self.header(ui);
                if self.page != 0 {
                    self.fit(ui, self.snap.inputs.len() + self.snap.devices.len())
                }
                if self.page == 0 {
                    self.mixer(ui)
                } else {
                    egui::ScrollArea::vertical()
                        .id_salt(self.page)
                        .auto_shrink([false, false])
                        .show(ui, |ui| match self.page {
                            1 => self.devices(ui),
                            2 => self.eq(ui),
                            _ => self.options(ui),
                        });
                }
            });
    }
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.save();
        let h = {
            let s = self.state.lock().unwrap();
            s.send(Command::Stop);
            s.tray
        };
        tray::post(h, WM_CLOSE);
        if let Some(t) = self.audio.take() {
            let _ = t.join();
        }
    }
}
