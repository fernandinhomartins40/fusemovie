//! "Create with the team" (docs/fusemovie/PLANO.md 5): the form on Home, then, while the agents
//! work, a column on the right with one card per agent, the Director's plan as a checklist and the
//! bar with Stop, Take over and "Undo everything by <agent>". At the end it offers Save, Redo with
//! another briefing and Export Reel. The run itself is `crate::team`.

use egui::{Align2, Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use serde_json::json;

use super::home::{RADIUS, button, compact, paragraph};
use super::new_doc::{field_label, field_style};
use crate::FilmcraftApp;
use crate::codex_panel::Provider;
use crate::icons::Icon;
use crate::native_dialogs::FileDialog;
use crate::team::{self, AgentState, Recipe, Role, Stage, TaskState, TeamStart};
use crate::theme::Tokens;

/// The formats the form offers: label, width, height of the sequence the team edits.
const FORMATS: [(&str, u32, u32); 3] = [("9:16", 1080, 1920), ("1:1", 1080, 1080), ("16:9", 1920, 1080)];
/// The built-in export preset of the end screen's "Export Reel" (H.264, 1080×1920).
pub(crate) const REEL_PRESET: &str = "Instagram Reels 1080×1920";

/// The form's fields.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Form {
    pub media: Vec<String>,
    pub briefing: String,
    /// Index into [`Recipe::ALL`].
    pub recipe: usize,
    pub duration: f64,
    /// Index into [`FORMATS`].
    pub format: usize,
    pub provider: Provider,
    pub error: String,
    /// The project with this media and format is made: a second Create only starts the team.
    pub prepared: bool,
}

impl Form {
    fn new(provider: Provider) -> Self {
        Self { media: Vec::new(), briefing: String::new(), recipe: 0, duration: 30.0, format: 0, provider, error: String::new(), prepared: false }
    }

    pub(super) fn add(&mut self, paths: Vec<String>) {
        let found = crate::create_ai::expand(paths);
        if found.is_empty() {
            self.error = tl!("No video, audio or image files there.").into();
            return;
        }
        for p in found {
            if !self.media.contains(&p) {
                self.media.push(p);
            }
        }
        self.prepared = false;
        self.error.clear();
    }
}

/// What this screen keeps in [`super::StudioState`].
#[derive(Default)]
pub struct TeamUi {
    pub(crate) form: Option<Form>,
    /// The last form a run started from, for "Redo with another briefing".
    last: Option<Form>,
    /// The column was closed after the run ended.
    closed: bool,
    /// What the last Save, Export or Undo said (`Err` in red).
    pub(crate) message: Option<Result<String, String>>,
    /// Where the column was drawn: the lock over the editor leaves it free.
    pub(crate) rect: Option<Rect>,
}

/// Home's entry: show the form, the provider from Settings.
pub(crate) fn open(app: &mut FilmcraftApp) {
    let provider = Provider::from_pref(&app.session.prefs.general.ai_provider);
    app.studio.team.form = Some(Form::new(provider));
}

/// The column shows: a run exists and the user didn't close it.
pub(crate) fn active(app: &FilmcraftApp) -> bool {
    !app.studio.team.closed && team::view(app).is_some()
}

/// The Create button: validates, prepares the project (the Create with AI's import, in the chosen
/// format) and starts the run. Nothing is made when the team couldn't start anyway.
fn create(app: &mut FilmcraftApp, ctx: &egui::Context) -> Result<(), String> {
    let Some(f) = app.studio.team.form.clone() else { return Ok(()) };
    if f.media.is_empty() {
        return Err(tl!("Add the clips to edit first.").into());
    }
    if f.briefing.trim().is_empty() {
        return Err(tl!("Write the briefing: what the video should be.").into());
    }
    if !(1.0..=600.0).contains(&f.duration) {
        return Err(tl!("The duration must be between 1 and 600 seconds.").into());
    }
    if app.team.locked() {
        return Err(tl!("The team is already working.").into());
    }
    if app.hooks.team.is_none() {
        return Err(tl!("The agent team is not available here.").into());
    }
    let (label, w, h) = FORMATS.get(f.format).copied().unwrap_or(FORMATS[0]);
    if !f.prepared {
        crate::create_ai::new_project(app, ctx, &f.media, Some((w, h)))?;
        if let Some(x) = app.studio.team.form.as_mut() {
            x.prepared = true;
        }
    }
    let recipe = Recipe::ALL.get(f.recipe).copied().unwrap_or(Recipe::ALL[0]);
    team::start(
        app,
        TeamStart { briefing: f.briefing.trim().into(), recipe, duration_s: f.duration, format: label.into(), provider: f.provider, shots: false },
    )?;
    app.studio.team.last = Some(f);
    show_run(app);
    Ok(())
}

/// A run started: the team's column shows over the Timeline, in place of the form.
pub(crate) fn show_run(app: &mut FilmcraftApp) {
    app.studio.team.form = None;
    app.studio.team.closed = false;
    app.studio.team.message = None;
    app.studio.bottom = super::bottom::Tab::Timeline;
}

/// The form, instead of Home's body.
pub(super) fn show_form(app: &mut FilmcraftApp, ui: &mut egui::Ui) {
    let t = app.tokens;
    let ctx = ui.ctx().clone();
    let Some(mut f) = app.studio.team.form.take() else { return };
    let before = f.clone();
    let area = ui.available_rect_before_wrap();
    let c = compact(area);
    ui.painter().rect_filled(area, 0.0, t.canvas);
    let foot = Rect::from_min_max(pos2(area.left(), area.bottom() - if c { 56.0 } else { 64.0 }), area.max);
    ui.painter().rect_filled(foot, 0.0, t.chrome);
    ui.painter().hline(foot.x_range(), foot.top(), Stroke::new(1.0, t.separator));

    let dropped: Vec<String> = ui.input(|i| i.raw.dropped_files.iter().map(|d| d.path().to_string_lossy().into_owned()).collect());
    if !dropped.is_empty() {
        f.add(dropped);
    }

    let pad = if c { 24.0 } else { 40.0 };
    let body = Rect::from_min_max(pos2(area.left() + pad, area.top() + pad * 0.8), pos2(area.right() - pad, foot.top() - 8.0));
    let mut y = body.top();
    y += paragraph(ui, pos2(body.left(), y), body.width(), tl!("Create with the team"), Tokens::semibold(if c { 22.0 } else { 28.0 }), t.text);
    y += 4.0;
    y += paragraph(
        ui,
        pos2(body.left(), y),
        body.width(),
        tl!("Drop your clips and say what the video should be: the agents edit it together."),
        Tokens::ui(14.0),
        t.text_dim,
    );
    y += if c { 12.0 } else { 20.0 };
    let gap = 28.0;
    let left_w = ((body.width() - gap) * 0.56).floor();
    let left = Rect::from_min_max(pos2(body.left(), y), pos2(body.left() + left_w, body.bottom()));
    let right = Rect::from_min_max(pos2(left.right() + gap, y), body.max);

    ui.scope_builder(egui::UiBuilder::new().max_rect(left), |ui| {
        field_style(t, ui);
        field_label(t, ui, tl!("Material"));
        let zone = Rect::from_min_size(ui.cursor().min, vec2(left.width(), if c { 74.0 } else { 96.0 }));
        ui.allocate_rect(zone, Sense::hover());
        drop_zone(app, ui, zone, &f);
        ui.add_space(8.0);
        field_label(t, ui, tl!("Briefing"));
        let r = ui.add(
            egui::TextEdit::multiline(&mut f.briefing)
                .desired_rows(2)
                .desired_width(left.width())
                .margin(vec2(10.0, 7.0))
                .hint_text(tl!("What should the video be?")),
        );
        app.auto.add_response("team.form.briefing", &r, tl!("Briefing"));
    });

    ui.scope_builder(egui::UiBuilder::new().max_rect(right), |ui| {
        field_style(t, ui);
        let w = right.width();
        field_label(t, ui, tl!("Recipe"));
        let name = Recipe::ALL.get(f.recipe).map_or("", |r| r.name());
        let r = craft_ui::ComboBox::from_id_salt("studio-team-recipe").width(w).selected_text(name).show_ui(ui, |ui| {
            for (i, rec) in Recipe::ALL.iter().enumerate() {
                ui.selectable_value(&mut f.recipe, i, rec.name());
            }
        });
        app.auto.add_response("team.form.recipe", &r.response, tl!("Recipe"));
        field_label(t, ui, tl!("Duration"));
        let r = ui.add_sized(vec2(w, 30.0), egui::DragValue::new(&mut f.duration).range(1.0..=600.0).suffix(" s"));
        app.auto.add_response("team.form.duration", &r, tl!("Duration"));
        field_label(t, ui, tl!("Format"));
        ui.horizontal(|ui| {
            for (i, (label, ..)) in FORMATS.iter().enumerate() {
                let r = ui.selectable_value(&mut f.format, i, *label);
                app.auto.add_response(&format!("team.form.format.{i}"), &r, label);
            }
        });
        field_label(t, ui, tl!("Provider"));
        ui.horizontal(|ui| {
            for p in Provider::ALL {
                let name = if p == Provider::Claude { tl!("Claude Code") } else { tl!("Codex") };
                let r = ui.selectable_value(&mut f.provider, p, name);
                app.auto.add_response(&format!("team.form.provider.{}", p.pref()), &r, name);
            }
        });
    });
    if f.media != before.media || f.format != before.format {
        f.prepared = false;
    }
    if f != before {
        f.error.clear();
    }

    let bh = if c { 34.0 } else { 36.0 };
    let back = button(app, ui, (pos2(foot.left() + 20.0, foot.center().y - bh / 2.0), bh), "team.form.back", tl!("Back"), None, false);
    let label = tl!("Create");
    let cw = ui.painter().layout_no_wrap(label.to_owned(), Tokens::semibold(14.0), t.text).size().x + 24.0 + 36.0;
    let ch = if c { 38.0 } else { 42.0 };
    let made = button(app, ui, (pos2(foot.right() - 20.0 - cw, foot.center().y - ch / 2.0), ch), "team.form.create", label, Some(Icon::Sparkle), true);
    if !f.error.is_empty() {
        let room = Rect::from_min_max(pos2(back.rect.right() + 20.0, foot.top()), pos2(made.rect.left() - 20.0, foot.bottom()));
        ui.painter().with_clip_rect(room).text(pos2(room.right(), foot.center().y), Align2::RIGHT_CENTER, &f.error, Tokens::ui(13.0), t.danger);
    }
    if back.clicked() {
        return;
    }
    app.studio.team.form = Some(f);
    if made.clicked()
        && let Err(e) = create(app, &ctx)
        && let Some(f) = app.studio.team.form.as_mut()
    {
        f.error = e;
    }
}

/// The material box: a count of files, or the invitation; a click picks a folder.
fn drop_zone(app: &mut FilmcraftApp, ui: &mut egui::Ui, r: Rect, f: &Form) {
    let t = app.tokens;
    let resp = ui.interact(r, egui::Id::unique("studio-team-drop"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    let label = if f.media.is_empty() {
        tl!("Drop a folder or clips here, or click to choose a folder").to_string()
    } else {
        tlf!("{n} files ready", n = f.media.len())
    };
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
    app.auto.add("team.form.material", r, &label);
    let lit = resp.hovered() || ui.input(|i| !i.raw.hovered_files.is_empty());
    if lit {
        ui.painter().rect_filled(r, 12.0, t.hover);
    }
    ui.painter().extend(egui::Shape::dashed_line(
        &super::home::rounded_outline(r.shrink(0.5), 12.0),
        Stroke::new(1.0, if lit { t.accent } else { t.field_border }),
        6.0,
        5.0,
    ));
    let p = ui.painter().with_clip_rect(r.shrink(8.0));
    let ink = if f.media.is_empty() { t.text_dim } else { t.text };
    p.text(pos2(r.center().x, r.center().y - if f.media.is_empty() { 0.0 } else { 9.0 }), Align2::CENTER_CENTER, &label, Tokens::semibold(13.5), ink);
    if let Some(first) = f.media.first() {
        let name = std::path::Path::new(first).file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        p.text(pos2(r.center().x, r.center().y + 11.0), Align2::CENTER_CENTER, name, Tokens::ui(12.0), t.text_dim);
    }
    if resp.clicked() {
        app.pick_ui(FileDialog::Folder { at: None }, |app, paths| {
            if let Some(f) = app.studio.team.form.as_mut() {
                f.add(paths);
            }
        });
    }
}

// ---- the run's column ----------------------------------------------------------------------------

enum Act {
    Stop,
    TakeOver,
    Undo(&'static str),
    Save,
    ExportReel,
    Redo,
    Close,
}

fn stage_text(s: &Stage) -> String {
    match s {
        Stage::Planning => tl!("The Director is planning").into(),
        Stage::Working => tl!("The team is editing").into(),
        Stage::Reviewing(n) => tlf!("Review, round {n}", n = n),
        Stage::Done => tl!("Done").into(),
        Stage::Stopped => tl!("Stopped").into(),
        Stage::TakenOver => tl!("You took over").into(),
        Stage::Failed(e) => e.clone(),
    }
}

fn state_text(s: &AgentState) -> String {
    match s {
        AgentState::Thinking => tl!("Thinking").into(),
        AgentState::Editing => tl!("Editing").into(),
        AgentState::Waiting => tl!("Waiting").into(),
        AgentState::Ready => tl!("Ready").into(),
        AgentState::Error(e) => e.clone(),
    }
}

/// The column in `rect`: header, the cards and the plan (scrolling), then the bar.
pub(crate) fn column(app: &mut FilmcraftApp, ui: &mut egui::Ui, rect: Rect) {
    let t = app.tokens;
    let Some(view) = team::view(app) else { return };
    app.studio.team.rect = Some(rect);
    let running = matches!(view.stage, Stage::Planning | Stage::Working | Stage::Reviewing(_));
    ui.painter().rect_filled(rect, 0.0, t.chrome);
    ui.painter().vline(rect.left(), rect.y_range(), Stroke::new(1.0, t.separator));
    let inner = rect.shrink2(vec2(12.0, 10.0));
    let p = ui.painter().with_clip_rect(rect);
    p.text(pos2(inner.left(), inner.top() + 10.0), Align2::LEFT_CENTER, tl!("Team"), Tokens::semibold(15.0), t.text);
    let bad = matches!(view.stage, Stage::Failed(_));
    p.text(pos2(inner.left(), inner.top() + 32.0), Align2::LEFT_CENTER, stage_text(&view.stage), Tokens::ui(12.5), if bad { t.danger } else { t.text_dim });

    // the bar's height: progress, an optional message, 2 rows of buttons (3 at the end) and Undo
    let message = app.studio.team.message.clone();
    let msg = message.as_ref().map(|m| {
        let (text, color) = match m {
            Ok(s) => (s.as_str(), t.text_dim),
            Err(e) => (e.as_str(), t.danger),
        };
        ui.painter().layout(text.to_owned(), Tokens::ui(12.0), color, inner.width())
    });
    let rows = if running { 1.0 } else { 2.0 };
    let undo_lines = {
        let (mut lines, mut x) = (1.0, 0.0);
        for r in undo_roles(&view) {
            let w = btn_width(ui, r.name()) + 8.0;
            if x + w > inner.width() && x > 0.0 {
                (lines, x) = (lines + 1.0, 0.0);
            }
            x += w;
        }
        lines
    };
    let bar_h = 34.0 + msg.as_ref().map_or(0.0, |g| g.size().y + 8.0) + rows * 42.0 + 20.0 + undo_lines * 40.0 + 6.0;
    let bar = Rect::from_min_max(pos2(rect.left() + 1.0, rect.bottom() - bar_h - 10.0), rect.max);
    ui.painter().rect_filled(bar, 0.0, t.chrome);
    ui.painter().hline(bar.x_range(), bar.top(), Stroke::new(1.0, t.separator));
    let list = Rect::from_min_max(pos2(inner.left(), inner.top() + 48.0), pos2(inner.right(), bar.top() - 6.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(list), |ui| {
        ui.set_clip_rect(list.intersect(ui.clip_rect()));
        egui::ScrollArea::vertical().id_salt("studio-team-scroll").auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            cards(app, ui, &view, list.width() - 6.0);
        });
    });

    // the bar
    let mut act = None;
    let done = view.tasks.iter().filter(|s| matches!(s, TaskState::Done | TaskState::Skipped)).count();
    let frac = if view.tasks.is_empty() { 0.0 } else { done as f32 / view.tasks.len() as f32 };
    let mut y = bar.top() + 12.0;
    let label = tlf!("{done} of {total} tasks", done = done, total = view.tasks.len());
    ui.painter().text(pos2(inner.left(), y + 5.0), Align2::LEFT_CENTER, label, Tokens::ui(12.0), t.text_dim);
    let track = Rect::from_min_size(pos2(inner.left(), y + 16.0), vec2(inner.width(), 6.0));
    ui.painter().rect_filled(track, 3.0, t.field_bg);
    ui.painter().rect_filled(Rect::from_min_size(track.min, vec2(track.width() * frac, 6.0)), 3.0, t.accent);
    app.auto.add("team.progress", track, &format!("{done}/{}", view.tasks.len()));
    y += 34.0;
    if let Some(g) = msg {
        let h = g.size().y;
        ui.painter().galley(pos2(inner.left(), y), g, t.text_dim);
        y += h + 8.0;
    }
    let items: Vec<Vec<(&str, &str, bool)>> = if running {
        vec![vec![("team.stop", tl!("Stop"), false), ("team.takeOver", tl!("Take over"), false)]]
    } else {
        vec![
            vec![("team.save", tl!("Save"), true), ("team.exportReel", tl!("Export Reel"), false)],
            vec![("team.redo", tl!("Redo with another briefing"), false), ("team.close", tl!("Close"), false)],
        ]
    };
    for row in items {
        let mut x = inner.left();
        for (id, text, primary) in row {
            let r = button(app, ui, (pos2(x, y), 34.0), id, text, None, primary);
            x = r.rect.right() + 8.0;
            if r.clicked() {
                act = Some(match id {
                    "team.stop" => Act::Stop,
                    "team.takeOver" => Act::TakeOver,
                    "team.save" => Act::Save,
                    "team.exportReel" => Act::ExportReel,
                    "team.redo" => Act::Redo,
                    _ => Act::Close,
                });
            }
        }
        y += 42.0;
    }
    // Undo everything by <agent>: one button per agent that edits
    ui.painter().text(pos2(inner.left(), y + 8.0), Align2::LEFT_CENTER, tl!("Undo everything by…"), Tokens::ui(12.0), t.text_dim);
    y += 20.0;
    let mut x = inner.left();
    for role in undo_roles(&view) {
        let w = btn_width(ui, role.name());
        if x + w > inner.right() && x > inner.left() {
            (x, y) = (inner.left(), y + 40.0);
        }
        let r = button(app, ui, (pos2(x, y), 32.0), &format!("team.undo.{}", role.id()), role.name(), None, false);
        x = r.rect.right() + 8.0;
        if r.clicked() {
            act = Some(Act::Undo(role.id()));
        }
    }
    if let Some(a) = act {
        apply(app, &ui.ctx().clone(), a);
    }
}

/// The agents whose work can be undone one by one.
fn undo_roles(view: &team::TeamView) -> Vec<Role> {
    view.agents.iter().map(|a| a.role).filter(|r| r.edits()).collect()
}

/// The width [`button`] gives `label`.
fn btn_width(ui: &egui::Ui, label: &str) -> f32 {
    ui.painter().layout_no_wrap(label.to_owned(), Tokens::ui(13.5), egui::Color32::WHITE).size().x + 36.0
}

/// One card per agent, then the plan.
fn cards(app: &mut FilmcraftApp, ui: &mut egui::Ui, view: &team::TeamView, w: f32) {
    let t = app.tokens;
    let clip = ui.clip_rect();
    for a in &view.agents {
        let (r, _) = ui.allocate_exact_size(vec2(w, 58.0), Sense::hover());
        let color = a.role.color(&t);
        let p = ui.painter().with_clip_rect(r.intersect(clip));
        p.rect(r, RADIUS, t.card, Stroke::new(1.0, t.separator), StrokeKind::Inside);
        let c = pos2(r.left() + 28.0, r.center().y);
        p.circle_filled(c, 15.0, color);
        p.text(c, Align2::CENTER_CENTER, a.role.name().chars().next().unwrap_or('?').to_uppercase().to_string(), Tokens::semibold(14.0), t.primary_text);
        p.text(pos2(r.left() + 52.0, r.top() + 18.0), Align2::LEFT_CENTER, a.role.name(), Tokens::semibold(13.0), t.text);
        let ink = if matches!(a.state, AgentState::Error(_)) { t.danger } else { color };
        p.text(pos2(r.right() - 10.0, r.top() + 18.0), Align2::RIGHT_CENTER, state_text(&a.state), Tokens::ui(12.0), ink);
        let last = match (a.last.is_empty(), a.step) {
            (false, _) => crate::codex_panel::strip_tag(&a.last).replace('\n', " "),
            (true, Some(n)) => tlf!("Step {n}", n = n),
            (true, None) => String::new(),
        };
        let text = p.with_clip_rect(Rect::from_min_max(pos2(r.left() + 52.0, r.top()), pos2(r.right() - 10.0, r.bottom())));
        text.text(pos2(r.left() + 52.0, r.top() + 40.0), Align2::LEFT_CENTER, last, Tokens::ui(12.0), t.text_dim);
        if r.intersects(clip) {
            app.auto.add(&format!("team.card.{}", a.role.id()), r.intersect(clip), a.role.name());
        }
    }
    let Some(plan) = &view.plan else { return };
    ui.add_space(6.0);
    ui.label(egui::RichText::new(tl!("Plan")).font(Tokens::semibold(14.0)).color(t.text));
    for (j, task) in plan.tarefas.iter().enumerate() {
        let state = view.tasks.get(j).copied().unwrap_or(TaskState::Pending);
        let who = task.role().map_or_else(|| task.papel.clone(), |r| r.name().to_string());
        let g =
            ui.painter().layout(format!("{who}: {}", task.descricao), Tokens::ui(12.5), if state == TaskState::Done { t.text_dim } else { t.text }, w - 30.0);
        let (r, _) = ui.allocate_exact_size(vec2(w, g.size().y.max(16.0) + 6.0), Sense::hover());
        let p = ui.painter().with_clip_rect(r.intersect(clip));
        let c = pos2(r.left() + 9.0, r.top() + 11.0);
        match state {
            TaskState::Done => {
                p.circle_filled(c, 7.0, t.accent);
                p.line_segment([c + vec2(-3.0, 0.0), c + vec2(-1.0, 2.5)], Stroke::new(1.6, t.primary_text));
                p.line_segment([c + vec2(-1.0, 2.5), c + vec2(3.5, -2.5)], Stroke::new(1.6, t.primary_text));
            }
            TaskState::Running => {
                p.circle_stroke(c, 7.0, Stroke::new(1.5, t.accent));
                p.circle_filled(c, 3.0, t.accent);
            }
            TaskState::Pending => {
                p.circle_stroke(c, 7.0, Stroke::new(1.5, t.field_border));
            }
            TaskState::Skipped => {
                p.hline((c.x - 4.0)..=(c.x + 4.0), c.y, Stroke::new(1.5, t.text_faint));
            }
        }
        p.galley(pos2(r.left() + 26.0, r.top() + 3.0), g, t.text);
        if r.intersects(clip) {
            app.auto.add(&format!("team.task.{j}"), r.intersect(clip), &task.descricao);
        }
    }
}

fn apply(app: &mut FilmcraftApp, ctx: &egui::Context, act: Act) {
    match act {
        Act::Stop => team::stop(app),
        Act::TakeOver => team::take_over(app),
        Act::Undo(id) => {
            let name = Role::from_plan(id).map_or(id, |r| r.name());
            app.studio.team.message = Some(team::undo_agent(app, id).map(|n| tlf!("{agent}: {n} edits taken back.", agent = name, n = n)));
        }
        Act::Save => {
            app.studio.team.message = Some(crate::menus::invoke(app, ctx, "file.save", json!({})).map(|_| tl!("Project saved.").to_string()));
        }
        Act::ExportReel => {
            let ok = crate::panels::export_mode::apply_preset(app, REEL_PRESET);
            let opened = if ok { crate::menus::invoke(app, ctx, "file.exportMedia", json!({})).map(|_| ()) } else { Err(app.ui.status.clone()) };
            app.studio.team.message = opened.err().map(Err);
        }
        Act::Redo => {
            let ui = &mut app.studio.team;
            let mut f = ui.last.clone().unwrap_or_else(|| Form::new(Provider::default()));
            // the next Create makes the project again, after the open one is saved or closed
            f.prepared = false;
            f.error.clear();
            ui.closed = true;
            ui.form = Some(f);
        }
        Act::Close => app.studio.team.closed = true,
    }
}
