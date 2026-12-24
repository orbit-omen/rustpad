#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod hotkey;
mod indexer;
mod search;

use config::Config;
use crossbeam_channel::Receiver;
use eframe::egui;
use hotkey::HotkeyEvent;
use indexer::{IndexItem, ItemKind};
use search::{eval_simple_math, fuzzy_search, parse_query, SearchQuery};
use std::sync::{Arc, Mutex};
use std::time::Instant;

fn main() -> eframe::Result<()> {
    let config = Config::load();
    let (tx, rx) = crossbeam_channel::unbounded();
    hotkey::start_hotkey_listener(tx);

    let items: Arc<Mutex<Vec<IndexItem>>> = Arc::new(Mutex::new(Vec::new()));
    let items_bg = Arc::clone(&items);
    let extra_dirs = config.extra_dirs.clone();
    std::thread::spawn(move || {
        let indexed = indexer::index_all(&extra_dirs);
        if let Ok(mut guard) = items_bg.lock() {
            *guard = indexed;
        }
    });

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("RustPad")
            .with_inner_size([720.0, 480.0])
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_visible(true),
        ..Default::default()
    };

    eframe::run_native(
        "RustPad",
        options,
        Box::new(move |_cc| Ok(Box::new(RustPadApp::new(config, rx, items)))),
    )
}

struct RustPadApp {
    config: Config,
    hotkey_rx: Receiver<HotkeyEvent>,
    items: Arc<Mutex<Vec<IndexItem>>>,
    query: String,
    selected: usize,
    visible: bool,
    opacity: f32,
    last_frame: Instant,
    web_query: Option<String>,
}

impl RustPadApp {
    fn new(
        config: Config,
        hotkey_rx: Receiver<HotkeyEvent>,
        items: Arc<Mutex<Vec<IndexItem>>>,
    ) -> Self {
        Self {
            config,
            hotkey_rx,
            items,
            query: String::new(),
            selected: 0,
            visible: true,
            opacity: 0.0,
            last_frame: Instant::now(),
            web_query: None,
        }
    }

    fn toggle(&mut self, ctx: &egui::Context) {
        self.visible = !self.visible;
        if self.visible {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            self.selected = 0;
        } else {
            self.web_query = None;
        }
        ctx.request_repaint();
    }

    fn hide(&mut self) {
        self.visible = false;
        self.web_query = None;
    }

    fn update_animation(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f32();
        self.last_frame = now;

        let duration = (self.config.animation_ms.max(1) as f32) / 1000.0;
        let step = dt / duration;

        let target = if self.visible { 1.0 } else { 0.0 };
        if (self.opacity - target).abs() > 0.001 {
            if self.opacity < target {
                self.opacity = (self.opacity + step).min(1.0);
            } else {
                self.opacity = (self.opacity - step).max(0.0);
            }
            ctx.request_repaint();
        } else if !self.visible && self.opacity <= 0.001 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
    }
}

impl eframe::App for RustPadApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        while let Ok(HotkeyEvent::Toggle) = self.hotkey_rx.try_recv() {
            self.toggle(ctx);
        }

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.hide();
        }

        self.update_animation(ctx);
        if self.opacity <= 0.001 && !self.visible {
            return;
        }

        let alpha = (self.opacity * 235.0) as u8;
        let bg = egui::Color32::from_rgba_unmultiplied(24, 24, 28, alpha);
        let frame = egui::Frame::none()
            .fill(bg)
            .rounding(16.0)
            .inner_margin(20.0)
            .stroke(egui::Stroke::new(
                1.0_f32,
                egui::Color32::from_rgba_unmultiplied(255, 255, 255, (self.opacity * 35.0) as u8),
            ));

        egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
            ui.set_opacity(self.opacity);

            // Search bar
            let response = ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .hint_text("Search apps, images (i:), docs (d:), Google (g:), or math...")
                    .desired_width(f32::INFINITY)
                    .font(egui::TextStyle::Heading),
            );
            if self.visible {
                response.request_focus();
            }

            ui.add_space(10.0);

            // Inline calculator preview
            if let Some(val) = eval_simple_math(&self.query) {
                ui.colored_label(
                    egui::Color32::from_rgb(130, 220, 160),
                    format!("= {val}"),
                );
                ui.add_space(6.0);
            }

            let parsed = parse_query(&self.query);
            if let SearchQuery::Web(q) = parsed {
                ui.label(format!("Inbuilt Google Search: \"{q}\""));
                if ui.button("Search in RustPad (WebView2)").clicked() && !q.is_empty() {
                    self.web_query = Some(q.to_string());
                }
                if let Some(ref wq) = self.web_query {
                    ui.add_space(8.0);
                    ui.label(format!(
                        "Embedded Google search queued for: https://www.google.com/search?q={wq}"
                    ));
                }
                return;
            }

            // Results list
            let results: Vec<IndexItem> = {
                let guard = self.items.lock().ok();
                guard
                    .as_ref()
                    .map(|all| {
                        fuzzy_search(all, parsed, self.config.max_results)
                            .into_iter()
                            .cloned()
                            .collect()
                    })
                    .unwrap_or_default()
            };

            if ctx.input(|i| i.key_pressed(egui::Key::ArrowDown)) && !results.is_empty() {
                self.selected = (self.selected + 1) % results.len();
            }
            if ctx.input(|i| i.key_pressed(egui::Key::ArrowUp)) && !results.is_empty() {
                self.selected = self.selected.checked_sub(1).unwrap_or(results.len() - 1);
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
                if let Some(item) = results.get(self.selected) {
                    let _ = open::that(&item.path);
                    self.hide();
                }
            }

            egui::ScrollArea::vertical().show(ui, |ui| {
                for (idx, item) in results.iter().enumerate() {
                    let badge = match item.kind {
                        ItemKind::App => "[APP]",
                        ItemKind::Image => "[IMG]",
                        ItemKind::Document => "[DOC]",
                    };
                    let label = format!("{badge}  {}", item.name);
                    let selected = idx == self.selected;
                    let row = ui.selectable_label(selected, label);
                    if row.clicked() {
                        let _ = open::that(&item.path);
                        self.hide();
                    }
                    if row.hovered() {
                        self.selected = idx;
                    }
                }
            });
        });
    }
}
