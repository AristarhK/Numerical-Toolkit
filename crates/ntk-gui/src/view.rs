use crate::chart::convergence;
use crate::workspace::{Active, Draft, Workspace};
use anyhow::Result;
use eframe::egui::{self, Align, Color32, RichText, Stroke, Ui};
use ntk_roots::{Method, StopReason};

const BG: Color32 = Color32::from_rgb(25, 27, 33);
const PANEL: Color32 = Color32::from_rgb(32, 35, 43);
const EDGE: Color32 = Color32::from_rgb(65, 69, 82);
const ACCENT: Color32 = Color32::from_rgb(192, 168, 249);
const TEAL: Color32 = Color32::from_rgb(125, 219, 194);
const MUTED: Color32 = Color32::from_rgb(167, 174, 193);
const WARN: Color32 = Color32::from_rgb(255, 182, 138);

#[derive(Clone, Copy, PartialEq)]
enum Panel {
    Connections,
    Studies,
}

#[derive(Clone, Copy, Default)]
struct Language {
    english: bool,
}
impl Language {
    fn t(self, ru: &'static str, en: &'static str) -> &'static str {
        if self.english {
            en
        } else {
            ru
        }
    }
    fn reason(self, reason: Option<StopReason>) -> &'static str {
        match reason {
            None => self.t("Ожидает результата", "Awaiting result"),
            Some(StopReason::ResidualTolerance) => {
                self.t("Достигнут допуск по невязке", "Residual tolerance met")
            }
            Some(StopReason::BracketTolerance) => {
                self.t("Достигнут допуск по интервалу", "Bracket tolerance met")
            }
            Some(StopReason::MaxEvaluations) => {
                self.t("Исчерпан бюджет вычислений", "Evaluation budget exhausted")
            }
            Some(StopReason::MaxIterations) => {
                self.t("Достигнут лимит итераций", "Iteration limit reached")
            }
            Some(StopReason::Stagnation) => self.t("Стагнация", "Stagnation"),
            Some(StopReason::InvalidBracket) => {
                self.t("Нет смены знака на интервале", "Invalid bracket")
            }
            Some(StopReason::Cancelled) => self.t("Расчёт отменён", "Cancelled"),
        }
    }
}

enum Action {
    New,
    Select(i64),
    Refresh,
    Create,
    Submit,
    Export,
}

pub(crate) struct Desktop {
    workspace: Workspace,
    connections: crate::connect::Connections,
    panel: Option<Panel>,
    studies: crate::studies::Studies,
    draft: Draft,
    creating: bool,
    lang: Language,
    reading: String,
    directory: String,
    feedback: Option<(String, bool)>,
}

fn card(ui: &mut Ui, inner: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0_f32, EDGE))
        .corner_radius(6)
        .inner_margin(16)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            inner(ui);
        });
}
fn title(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(27.0).strong());
}
fn label(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).color(MUTED));
}
fn button(ui: &mut Ui, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).strong().color(BG))
            .fill(ACCENT)
            .min_size(egui::vec2(0.0, 32.0)),
    )
}
fn edit(ui: &mut Ui, caption: &str, value: &mut String) {
    label(ui, caption);
    ui.add(
        egui::TextEdit::singleline(value)
            .desired_width(f32::INFINITY)
            .font(egui::TextStyle::Monospace),
    );
}
fn metric(ui: &mut Ui, caption: &str, value: &str) {
    label(ui, caption);
    ui.label(RichText::new(value).monospace().size(17.0));
}
fn method_name(m: Method) -> &'static str {
    match m {
        Method::BrentDekker => "Brent–Dekker",
        Method::Bisection => "Bisection",
    }
}

impl Desktop {
    pub(crate) fn new(ctx: &egui::Context, workspace: Workspace) -> Self {
        ctx.set_theme(egui::ThemePreference::Dark);
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = BG;
        visuals.extreme_bg_color = Color32::from_rgb(19, 21, 27);
        visuals.selection.bg_fill = Color32::from_rgb(71, 61, 97);
        visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);
        visuals.widgets.inactive.bg_fill = Color32::from_rgb(47, 51, 61);
        ctx.set_visuals_of(egui::Theme::Dark, visuals);
        ctx.style_mut(|s| {
            s.spacing.item_spacing = egui::vec2(9.0, 7.0);
            s.spacing.button_padding = egui::vec2(10.0, 5.0);
        });
        let mut app = Self {
            workspace,
            connections: Default::default(),
            panel: None,
            studies: Default::default(),
            draft: Draft::default(),
            creating: true,
            lang: Language::default(),
            reading: String::new(),
            directory: "results".into(),
            feedback: None,
        };
        if let Some(row) = app.workspace.rows.first() {
            app.dispatch(Action::Select(row.id));
        }
        app
    }

    fn dispatch(&mut self, action: Action) {
        let l = self.lang;
        let result: Result<Option<String>> = (|| {
            match action {
                Action::New => {
                    self.panel = None;
                    self.creating = true;
                    self.draft = Draft::default();
                    if l.english {
                        self.draft.name = "Heater".into();
                    }
                }
                Action::Select(id) => {
                    self.workspace.select(id)?;
                    self.panel = None;
                    self.creating = false;
                    self.reading.clear();
                }
                Action::Refresh => {
                    self.workspace.refresh()?;
                    if !self.creating {
                        if let Some(active) = &self.workspace.active {
                            self.workspace.select(active.row.id)?;
                            self.reading.clear();
                        }
                    }
                }
                Action::Create => {
                    self.workspace.create(&self.draft)?;
                    self.creating = false;
                    self.reading.clear();
                }
                Action::Submit => {
                    self.workspace.submit(&self.reading)?;
                    self.reading.clear();
                }
                Action::Export => {
                    let path = self.workspace.export(&self.directory)?;
                    return Ok(Some(format!(
                        "{} {}.csv / .json",
                        l.t("Сохранено", "Saved"),
                        path.display()
                    )));
                }
            }
            Ok(None)
        })();
        self.feedback = match result {
            Ok(message) => message.map(|text| (text, false)),
            Err(error) => Some((format!("{error:#}"), true)),
        };
    }

    fn frame(&mut self, ctx: &egui::Context) {
        let mut action = None;
        if let Some(result) = self.connections.poll(ctx) {
            let refresh = self.workspace.refresh();
            match (result, refresh) {
                (Ok(id), Ok(())) => self.dispatch(Action::Select(id)),
                (Err(e), _) | (_, Err(e)) => self.feedback = Some((format!("{e:#}"), true)),
            }
        }
        let l = self.lang;
        egui::TopBottomPanel::top("masthead")
            .frame(egui::Frame::new().fill(PANEL).inner_margin(12))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("NTK")
                            .color(ACCENT)
                            .strong()
                            .monospace()
                            .size(19.0),
                    );
                    ui.separator();
                    ui.label(RichText::new("Numerical Toolkit").size(17.0));
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        ui.selectable_value(&mut self.lang.english, true, "EN");
                        ui.selectable_value(&mut self.lang.english, false, "RU");
                    });
                });
            });
        egui::TopBottomPanel::bottom("location")
            .frame(egui::Frame::new().fill(PANEL).inner_margin(6))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(TEAL, "SQLite");
                    ui.separator();
                    ui.monospace(
                        self.workspace
                            .dir
                            .join("experiments/ntk.sqlite3")
                            .display()
                            .to_string(),
                    );
                });
            });
        egui::SidePanel::left("experiments")
            .default_width(212.0)
            .min_width(168.0)
            .max_width(330.0)
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(29, 31, 38))
                    .inner_margin(14),
            )
            .show(ctx, |ui| {
                ui.add_space(10.0);
                ui.label(
                    RichText::new(l.t("Эксперименты", "Experiments"))
                        .size(18.0)
                        .strong(),
                );
                ui.add_space(5.0);
                if button(ui, l.t("+  Новый эксперимент", "+  New experiment")).clicked()
                {
                    action = Some(Action::New);
                }
                if ui
                    .selectable_label(
                        self.panel == Some(Panel::Connections),
                        l.t("Подключение решателя", "Solver connection"),
                    )
                    .clicked()
                {
                    self.panel = Some(Panel::Connections);
                    self.feedback = None;
                }
                if ui
                    .selectable_label(
                        self.panel == Some(Panel::Studies),
                        l.t("Численные исследования", "Numerical studies"),
                    )
                    .clicked()
                {
                    self.panel = Some(Panel::Studies);
                    self.feedback = None;
                }
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    label(
                        ui,
                        &format!(
                            "{}  {}",
                            l.t("Сохранено", "Saved"),
                            self.workspace.rows.len()
                        ),
                    );
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button(l.t("Обновить", "Refresh")).clicked() {
                            action = Some(Action::Refresh);
                        }
                    });
                });
                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt("saved list")
                    .show(ui, |ui| {
                        for row in &self.workspace.rows {
                            let selected = self.panel.is_none()
                                && !self.creating
                                && self
                                    .workspace
                                    .active
                                    .as_ref()
                                    .is_some_and(|a| a.row.id == row.id);
                            if ui
                                .selectable_label(selected, format!("#{:03}  {}", row.id, row.name))
                                .on_hover_text(&row.name)
                                .clicked()
                            {
                                action = Some(Action::Select(row.id));
                            }
                        }
                    });
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG).inner_margin(24))
            .show(ctx, |ui| {
                if let Some((message, error)) = &self.feedback {
                    ui.colored_label(if *error { WARN } else { TEAL }, message);
                    ui.separator();
                }
                egui::ScrollArea::vertical()
                    .id_salt(if self.creating { "setup" } else { "analysis" })
                    .show(ui, |ui| {
                        if self.panel == Some(Panel::Studies) {
                            self.studies.show(ui, &self.workspace.dir, l.english);
                        } else if self.panel == Some(Panel::Connections) {
                            let id = self
                                .workspace
                                .active
                                .as_ref()
                                .filter(|a| {
                                    a.state.config().model_hash.starts_with("sha256:")
                                        && a.report.stop_reason.is_none()
                                })
                                .map(|a| a.row.id);
                            self.connections
                                .show(ui, &self.workspace.dir, id, l.english);
                        } else if self.creating {
                            if setup(ui, &mut self.draft, l) {
                                action = Some(Action::Create);
                            }
                        } else if let Some(active) = &self.workspace.active {
                            if let Some(new_action) =
                                analysis(ui, active, &mut self.reading, &mut self.directory, l)
                            {
                                action = Some(new_action);
                            }
                        }
                    });
            });
        if let Some(action) = action {
            self.dispatch(action);
            ctx.request_repaint();
        }
    }
}

impl eframe::App for Desktop {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.frame(ctx);
    }
}

fn setup(ui: &mut Ui, draft: &mut Draft, l: Language) -> bool {
    title(ui, l.t("Новый эксперимент", "New experiment"));
    ui.add_space(6.0);
    card(ui, |ui| {
        label(ui, l.t("Название эксперимента", "Experiment name"));
        ui.add(egui::TextEdit::singleline(&mut draft.name).desired_width(f32::INFINITY));
        ui.add_space(3.0);
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(
                &mut draft.synthetic,
                true,
                l.t("Синтетическая модель", "Synthetic model"),
            );
            ui.selectable_value(
                &mut draft.synthetic,
                false,
                l.t("Ручной ввод", "Manual input"),
            );
        });
        if draft.synthetic {
            ui.colored_label(
                TEAL,
                RichText::new("T(P) = 20 + 12P − 0.04P²")
                    .monospace()
                    .size(18.0),
            );
            label(
                ui,
                l.t(
                    "Аналитический нагреватель · P в кВт, T в °C",
                    "Analytical heater · P in kW, T in °C",
                ),
            );
        } else {
            label(ui,l.t("Каждую точку рассчитывайте во внешней программе. Укажите версию модели, параметры и единицы.","Evaluate each point in your solver. Identify the model version, quantities and units."));
            ui.columns(2, |cols| {
                edit(&mut cols[0], "Model ID", &mut draft.model.model_id);
                edit(
                    &mut cols[1],
                    l.t("Хеш / версия модели", "Model hash / revision"),
                    &mut draft.model.model_hash,
                );
            });
            ui.columns(4, |cols| {
                edit(
                    &mut cols[0],
                    l.t("Параметр", "Parameter"),
                    &mut draft.model.parameter_name,
                );
                edit(
                    &mut cols[1],
                    l.t("Единица", "Unit"),
                    &mut draft.model.parameter_unit,
                );
                edit(
                    &mut cols[2],
                    l.t("Выход", "Output"),
                    &mut draft.model.output_name,
                );
                edit(
                    &mut cols[3],
                    l.t("Единица", "Unit"),
                    &mut draft.model.output_unit,
                );
            });
        }
    });
    ui.add_space(5.0);
    card(ui, |ui| {
        ui.label(
            RichText::new(l.t("Поиск корня", "Root finding"))
                .strong()
                .size(17.0),
        );
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut draft.method, Method::BrentDekker, "Brent–Dekker");
            ui.selectable_value(
                &mut draft.method,
                Method::Bisection,
                l.t("Бисекция", "Bisection"),
            );
        });
        let (param, unit, output, outunit) = if draft.synthetic {
            ("P", "kW", "T", "°C")
        } else {
            (
                draft.model.parameter_name.as_str(),
                draft.model.parameter_unit.as_str(),
                draft.model.output_name.as_str(),
                draft.model.output_unit.as_str(),
            )
        };
        ui.columns(3, |cols| {
            edit(
                &mut cols[0],
                &format!("{param} min · {unit}"),
                &mut draft.lower,
            );
            edit(
                &mut cols[1],
                &format!("{param} max · {unit}"),
                &mut draft.upper,
            );
            edit(
                &mut cols[2],
                &format!("{} {output} · {outunit}", l.t("Цель", "Target")),
                &mut draft.target,
            );
        });
        ui.collapsing(
            l.t("Допуски и бюджет", "Tolerances and budget"),
            |ui| {
                ui.columns(3, |cols| {
                    edit(&mut cols[0], "x abs", &mut draft.abs);
                    edit(&mut cols[1], "x rel", &mut draft.rel);
                    edit(&mut cols[2], "f abs", &mut draft.residual);
                });
                ui.columns(2, |cols| {
                    edit(
                        &mut cols[0],
                        l.t("Лимит итераций", "Iteration limit"),
                        &mut draft.max_iterations,
                    );
                    edit(
                        &mut cols[1],
                        l.t("Лимит вычислений", "Evaluation limit"),
                        &mut draft.max_evaluations,
                    );
                });
            },
        );
    });
    ui.add_space(8.0);
    let caption = if draft.synthetic {
        l.t("Рассчитать и сохранить", "Calculate and save")
    } else {
        l.t("Получить первую точку", "Request first point")
    };
    button(ui, caption).clicked()
}

fn argument_display(value: Option<f64>) -> String {
    match value {
        None => "—".into(),
        Some(x) if x != 0.0 && !(1e-5..1e8).contains(&x.abs()) => format!("{x:.8e}"),
        Some(x) => format!("{x:.9}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .into(),
    }
}

fn analysis(
    ui: &mut Ui,
    active: &Active,
    reading: &mut String,
    directory: &mut String,
    l: Language,
) -> Option<Action> {
    let mut action = None;
    let cfg = active.state.config();
    let report = &active.report;
    let synthetic = active
        .state
        .results()
        .first()
        .is_some_and(|r| r.metadata.get("synthetic").is_some_and(|v| v == "true"));
    let mode = if cfg.model_hash.starts_with("sha256:")
        && active
            .state
            .results()
            .iter()
            .all(|r| r.metadata.contains_key("run_dir"))
    {
        l.t("Внешний решатель", "External solver")
    } else if synthetic {
        l.t("Синтетическая модель", "Synthetic model")
    } else {
        l.t("Ручной ввод", "Manual input")
    };
    title(ui, &active.row.name);
    ui.horizontal_wrapped(|ui| {
        ui.colored_label(ACCENT, mode);
        ui.separator();
        label(
            ui,
            if report.method == Method::Bisection {
                l.t("Бисекция", "Bisection")
            } else {
                method_name(report.method)
            },
        );
        ui.separator();
        label(
            ui,
            &format!(
                "{} {} = {} {}",
                l.t("Цель", "Target"),
                cfg.output_name,
                cfg.target,
                cfg.output_unit
            ),
        );
    });
    ui.add_space(5.0);
    card(ui, |ui| {
        let reason = report.stop_reason;
        let color = match reason {
            Some(r) if r.converged() => TEAL,
            Some(_) => WARN,
            None => ACCENT,
        };
        ui.colored_label(color, RichText::new(l.reason(reason)).strong());
        if let Some(message) = &active.blocked {
            ui.colored_label(WARN, message);
        }
        ui.columns(4, |cols| {
            metric(
                &mut cols[0],
                &format!("{} · {}", cfg.parameter_name, cfg.parameter_unit),
                &argument_display(report.root),
            );
            metric(
                &mut cols[1],
                &format!("{} · {}", l.t("Невязка", "Residual"), cfg.output_unit),
                &report
                    .residual
                    .map_or_else(|| "—".into(), |r| format!("{r:.3e}")),
            );
            metric(
                &mut cols[2],
                l.t("Итерации", "Iterations"),
                &report.iterations.to_string(),
            );
            metric(
                &mut cols[3],
                l.t("Вычисления", "Evaluations"),
                &report.evaluations.to_string(),
            );
        });
    });
    if let Some(next) = active.next {
        ui.add_space(5.0);
        card(ui, |ui| {
            label(ui, l.t("Следующая точка", "Next evaluation"));
            ui.label(
                RichText::new(format!(
                    "{} = {} {}",
                    cfg.parameter_name, next, cfg.parameter_unit
                ))
                .monospace()
                .color(ACCENT)
                .size(20.0),
            );
            label(
                ui,
                &format!(
                    "{} {} · {}",
                    l.t("Результат расчёта", "Calculated output"),
                    cfg.output_name,
                    cfg.output_unit
                ),
            );
            ui.horizontal_wrapped(|ui| {
                let field = ui.add(
                    egui::TextEdit::singleline(reading)
                        .font(egui::TextStyle::Monospace)
                        .desired_width(140.0),
                );
                let enter =
                    field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
                if button(ui, l.t("Принять результат", "Submit result")).clicked() || enter
                {
                    action = Some(Action::Submit);
                }
            });
        });
    }
    ui.add_space(6.0);
    ui.label(
        RichText::new(l.t("Сходимость", "Convergence"))
            .strong()
            .size(17.0),
    );
    convergence(ui, report, &cfg.output_unit, l.english);
    ui.add_space(6.0);
    if !report.history.is_empty() {
        ui.label(
            RichText::new(l.t("История вычислений", "Evaluation history"))
                .strong()
                .size(17.0),
        );
        egui::ScrollArea::both()
            .id_salt("history table")
            .max_height(180.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                egui::Grid::new("history values")
                    .striped(true)
                    .min_col_width(50.0)
                    .spacing([16.0, 4.0])
                    .show(ui, |ui| {
                        for name in [
                            "№",
                            l.t("Итерация", "Iteration"),
                            &format!("{} ({})", cfg.parameter_name, cfg.parameter_unit),
                            &format!("{} ({})", cfg.output_name, cfg.output_unit),
                            l.t("Невязка", "Residual"),
                            l.t("Шаг", "Step"),
                        ] {
                            label(ui, name);
                        }
                        ui.end_row();
                        for (entry, result) in
                            report.history.iter().zip(active.state.results()).rev()
                        {
                            ui.monospace(entry.evaluation.to_string());
                            ui.monospace(entry.iteration.to_string());
                            ui.monospace(argument_display(Some(entry.x)));
                            ui.monospace(argument_display(
                                result.outputs.get(&cfg.output_name).map(|q| q.value),
                            ));
                            ui.monospace(format!("{:.5e}", entry.value));
                            let step = match entry.step {
                                ntk_roots::StepKind::Endpoint => l.t("Граница", "Endpoint"),
                                ntk_roots::StepKind::Bisection => l.t("Бисекция", "Bisection"),
                                ntk_roots::StepKind::Secant => l.t("Секущая", "Secant"),
                                ntk_roots::StepKind::InverseQuadratic => "IQI",
                            };
                            ui.label(step);
                            ui.end_row();
                        }
                    });
            });
    }
    ui.collapsing(
        l.t("Модель и журнал", "Model and diagnostics"),
        |ui| {
            label(ui, "Model ID");
            ui.monospace(&cfg.model_id);
            label(ui, l.t("Версия модели", "Model revision"));
            ui.monospace(&cfg.model_hash);
            if let Some([a, b]) = report.bracket {
                ui.monospace(format!("[{}, {}] {}", a, b, cfg.parameter_unit));
            }
            if let Some(bound) = report.error_bound {
                label(
                    ui,
                    &format!(
                        "{} ≤ {bound:.6e} {}",
                        l.t(
                            "Оценка ошибки при непрерывной функции",
                            "Error bound assuming continuity"
                        ),
                        cfg.parameter_unit
                    ),
                );
            }
            for (i, result) in active.state.results().iter().enumerate() {
                for message in &result.diagnostics {
                    ui.label(format!("#{}  {message}", i + 1));
                }
            }
            for failure in active.state.failures() {
                ui.colored_label(WARN, &failure.error);
            }
        },
    );
    ui.separator();
    label(ui, l.t("Каталог экспорта", "Export directory"));
    ui.horizontal_wrapped(|ui| {
        ui.add(egui::TextEdit::singleline(directory).desired_width(240.0));
        if ui
            .button(l.t("Экспорт CSV и JSON", "Export CSV and JSON"))
            .clicked()
        {
            action = Some(Action::Export);
        }
    });
    action
}
