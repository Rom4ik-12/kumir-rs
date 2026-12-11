mod actor_views;
mod examples;
mod highlight;
mod runner;

use eframe::egui;
use kumir_actors::{ActorKind, ActorSystem};
use kumir_core::{lexer::tokenize, parser::parse};
use runner::{spawn_execution, ExecStatus, RunnerShared};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 820.0])
            .with_min_inner_size([900.0, 600.0])
            .with_title("Кумир-RS — Среда разработки"),
        ..Default::default()
    };

    eframe::run_native(
        "Kumir-RS",
        options,
        Box::new(|cc| Ok(Box::new(KumirIdeApp::new(cc)))),
    )
}

struct KumirIdeApp {
    code: String,
    current_file: Option<PathBuf>,
    diagnostics: Vec<String>,
    input_line: String,
    selected_actor: ActorKind,
    actors: Arc<Mutex<ActorSystem>>,
    runner: Arc<RunnerShared>,
    painter_tex: Option<egui::TextureHandle>,
    painter_ver: u64,
    draw_cam: actor_views::CanvasCamera,
    turtle_cam: actor_views::CanvasCamera,
    dark_mode: bool,
    delay_ms: u64,
}

impl KumirIdeApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let code = examples::EXAMPLES[0].code.to_string();
        let mut app = Self {
            code,
            current_file: None,
            diagnostics: Vec::new(),
            input_line: String::new(),
            selected_actor: ActorKind::Robot,
            actors: Arc::new(Mutex::new(ActorSystem::default())),
            runner: RunnerShared::new(),
            painter_tex: None,
            painter_ver: 0,
            draw_cam: actor_views::CanvasCamera::default(),
            turtle_cam: actor_views::CanvasCamera::default(),
            dark_mode: true,
            delay_ms: 35,
        };
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        app.check_syntax();
        app
    }

    fn check_syntax(&mut self) {
        self.diagnostics.clear();
        match tokenize(&self.code) {
            Err(errs) => {
                for e in errs {
                    self.diagnostics.push(e.to_string());
                }
            }
            Ok(tokens) => {
                if let Err(errs) = parse(&tokens) {
                    for e in errs {
                        self.diagnostics.push(e.to_string());
                    }
                }
            }
        }
    }

    fn start_run(&mut self, ctx: &egui::Context, step: bool) {
        let status = self.runner.status.lock().unwrap().clone();
        if matches!(status, ExecStatus::PausedAt(_)) {
            if step {
                self.runner.step_once();
            } else {
                self.runner.resume();
            }
            return;
        }
        if matches!(status, ExecStatus::Running | ExecStatus::WaitingInput) {
            return;
        }

        self.actors.lock().unwrap().reset_execution_state();
        *self.runner.actor_delay_ms.lock().unwrap() = self.delay_ms;

        // Auto-select actor tab if `использовать` is present
        for line in self.code.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed
                .strip_prefix("использовать ")
                .or_else(|| trimmed.strip_prefix("use "))
            {
                if let Some(kind) = ActorKind::from_name(rest) {
                    self.selected_actor = kind;
                    break;
                }
            }
        }

        spawn_execution(
            self.code.clone(),
            self.runner.clone(),
            self.actors.clone(),
            ctx.clone(),
            step,
        );
    }
}

impl eframe::App for KumirIdeApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let status = self.runner.status.lock().unwrap().clone();
        let is_running = matches!(
            status,
            ExecStatus::Running | ExecStatus::PausedAt(_) | ExecStatus::WaitingInput
        );

        // Keyboard shortcuts F9 / F8
        if ctx.input(|i| i.key_pressed(egui::Key::F9)) {
            self.start_run(ctx, false);
        }
        if ctx.input(|i| i.key_pressed(egui::Key::F8)) {
            self.start_run(ctx, true);
        }

        // Top Toolbar
        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.heading("Кумир-RS");
                ui.separator();

                if ui.button("Новый").clicked() {
                    self.code = "алг Главный\nнач\n    \nкон\n".to_string();
                    self.current_file = None;
                    self.check_syntax();
                }

                if ui.button("Открыть...").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("Кумир", &["kum", "txt"])
                        .pick_file()
                    {
                        if let Ok(content) = std::fs::read_to_string(&path) {
                            self.code = content;
                            self.current_file = Some(path);
                            self.check_syntax();
                        }
                    }
                }

                if ui.button("Сохранить").clicked() {
                    let target = self.current_file.clone().or_else(|| {
                        rfd::FileDialog::new()
                            .add_filter("Кумир", &["kum"])
                            .set_file_name("program.kum")
                            .save_file()
                    });
                    if let Some(path) = target {
                        if std::fs::write(&path, &self.code).is_ok() {
                            self.current_file = Some(path);
                        }
                    }
                }

                ui.menu_button("Примеры ▾", |ui| {
                    for ex in examples::EXAMPLES {
                        if ui.button(ex.title).clicked() {
                            self.code = ex.code.to_string();
                            self.current_file = None;
                            self.check_syntax();
                            ui.close_menu();
                        }
                    }
                });

                ui.separator();

                let run_label = if matches!(status, ExecStatus::PausedAt(_)) {
                    "▶ Продолжить (F9)"
                } else {
                    "▶ Выполнить (F9)"
                };
                if ui.button(run_label).clicked() {
                    self.start_run(ctx, false);
                }

                if ui.button("⏭ Шаг (F8)").clicked() {
                    self.start_run(ctx, true);
                }

                if ui.add_enabled(is_running, egui::Button::new("⏹ Стоп")).clicked() {
                    self.runner.stop();
                }

                if ui.add_enabled(!is_running, egui::Button::new("🔄 Сброс")).clicked() {
                    self.actors.lock().unwrap().reset_execution_state();
                    self.runner.output.lock().unwrap().clear();
                    *self.runner.status.lock().unwrap() = ExecStatus::Idle;
                }

                ui.separator();
                ui.label("Задержка:");
                if ui
                    .add(egui::Slider::new(&mut self.delay_ms, 0..=200).suffix(" мс"))
                    .changed()
                {
                    *self.runner.actor_delay_ms.lock().unwrap() = self.delay_ms;
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let theme_icon = if self.dark_mode { "☀" } else { "🌙" };
                    if ui.button(theme_icon).clicked() {
                        self.dark_mode = !self.dark_mode;
                        ctx.set_visuals(if self.dark_mode {
                            egui::Visuals::dark()
                        } else {
                            egui::Visuals::light()
                        });
                    }
                });
            });
        });

        // Bottom Console & Diagnostics
        egui::TopBottomPanel::bottom("console")
            .resizable(true)
            .default_height(180.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.strong("Вывод программы");
                    ui.separator();
                    match &status {
                        ExecStatus::Idle => ui.label("Готов"),
                        ExecStatus::Running => ui.colored_label(egui::Color32::LIGHT_BLUE, "Выполняется..."),
                        ExecStatus::PausedAt(line) => {
                            ui.colored_label(egui::Color32::YELLOW, format!("Пауза на строке {line}"))
                        }
                        ExecStatus::WaitingInput => {
                            ui.colored_label(egui::Color32::GOLD, "Ожидается ввод (введите строку и нажмите Enter)")
                        }
                        ExecStatus::Finished => {
                            ui.colored_label(egui::Color32::LIGHT_GREEN, "Выполнение завершено")
                        }
                        ExecStatus::Error(err) => {
                            ui.colored_label(egui::Color32::RED, format!("Ошибка: {err}"))
                        }
                    };
                });

                if !self.diagnostics.is_empty() {
                    ui.group(|ui| {
                        for d in self.diagnostics.iter().take(3) {
                            ui.colored_label(egui::Color32::from_rgb(255, 110, 110), d);
                        }
                    });
                }

                let output_text = self.runner.output.lock().unwrap().clone();
                egui::ScrollArea::vertical()
                    .id_salt("console_scroll")
                    .max_height(ui.available_height() - 32.0)
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::multiline(&mut output_text.as_str())
                                .font(egui::TextStyle::Monospace)
                                .desired_width(f32::INFINITY),
                        );
                    });

                ui.horizontal(|ui| {
                    ui.label("Ввод:");
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.input_line)
                            .desired_width(ui.available_width() - 90.0)
                            .font(egui::TextStyle::Monospace),
                    );
                    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if (ui.button("Отправить").clicked() || enter) && !self.input_line.is_empty() {
                        let line = std::mem::take(&mut self.input_line);
                        self.runner.output.lock().unwrap().push_str(&format!("> {line}\n"));
                        self.runner.send_input(line);
                        resp.request_focus();
                    }
                });
            });

        // Right Actor Panel
        egui::SidePanel::right("actors_panel")
            .resizable(true)
            .default_width(420.0)
            .min_width(300.0)
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for kind in [
                        ActorKind::Robot,
                        ActorKind::Draw,
                        ActorKind::Turtle,
                        ActorKind::Grasshopper,
                        ActorKind::Vodoley,
                        ActorKind::Painter,
                    ] {
                        ui.selectable_value(&mut self.selected_actor, kind, kind.display_name());
                    }
                });
                ui.separator();

                let mut sys = self.actors.lock().unwrap();
                match self.selected_actor {
                    ActorKind::Robot => {
                        actor_views::draw_robot_view(ui, &mut sys.robot, !is_running);
                    }
                    ActorKind::Draw => {
                        actor_views::draw_draw_view(ui, &sys.draw, &mut self.draw_cam);
                    }
                    ActorKind::Turtle => {
                        actor_views::draw_turtle_view(ui, &sys.turtle, &mut self.turtle_cam);
                    }
                    ActorKind::Grasshopper => {
                        actor_views::draw_grasshopper_view(ui, &mut sys.grasshopper);
                    }
                    ActorKind::Vodoley => {
                        actor_views::draw_vodoley_view(ui, &mut sys.vodoley);
                    }
                    ActorKind::Painter => {
                        actor_views::draw_painter_view(
                            ui,
                            &sys.painter,
                            &mut self.painter_tex,
                            &mut self.painter_ver,
                        );
                    }
                }
            });

        // Center Code Editor
        egui::CentralPanel::default().show(ctx, |ui| {
            let active_line = match status {
                ExecStatus::PausedAt(l) => Some(l),
                _ => None,
            };
            let dark = self.dark_mode;
            let font_size = 15.0;

            egui::ScrollArea::vertical()
                .id_salt("editor_scroll")
                .show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        // Line numbers gutter
                        let line_count = self.code.lines().count().max(1);
                        let mut gutter = String::new();
                        for ln in 1..=line_count {
                            if active_line == Some(ln) {
                                gutter.push_str(&format!("▶{ln:>3}\n"));
                            } else {
                                gutter.push_str(&format!(" {ln:>3}\n"));
                            }
                        }
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(gutter)
                                    .monospace()
                                    .size(font_size)
                                    .color(egui::Color32::GRAY),
                            )
                            .selectable(false),
                        );

                        let mut layouter = |ui: &egui::Ui, string: &str, wrap_width: f32| {
                            let mut job = highlight::highlight_kumir(string, font_size, dark);
                            job.wrap.max_width = wrap_width;
                            ui.fonts(|f| f.layout_job(job))
                        };

                        let resp = ui.add_sized(
                            ui.available_size(),
                            egui::TextEdit::multiline(&mut self.code)
                                .font(egui::FontId::monospace(font_size))
                                .code_editor()
                                .desired_width(f32::INFINITY)
                                .layouter(&mut layouter),
                        );
                        if resp.changed() {
                            self.check_syntax();
                        }
                    });
                });
        });
    }
}
