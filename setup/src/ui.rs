//! The setup's screens, drawn in software with the launcher's palette and
//! typeface. Nothing here touches Windows, so every screen can be rendered
//! to an image by the tests (`GUGU_PREVIEW_DIR`).

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use tiny_skia::{
    Color, FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Mask, Paint, Path, PathBuilder, Pixmap, Point,
    PremultipliedColorU8, RadialGradient, Rect, SpreadMode, Stroke, Transform,
};

use crate::logo;
use crate::strings::Strings;

pub const WIDTH: f32 = 760.0;
pub const HEIGHT: f32 = 440.0;
const VERSION: &str = env!("CARGO_PKG_VERSION");

const HERO_W: f32 = 320.0;
const LEFT: f32 = 364.0;
const RIGHT: f32 = WIDTH - 44.0;
const LOGO_W: f32 = 212.0;
const LOGO_CENTER: (f32, f32) = (HERO_W / 2.0, HEIGHT / 2.0);
const TRANSITION: f32 = 0.24;
/// How long the finished screen stays before the launcher opens by itself.
const OPENING_HOLD: f32 = 1.3;

type Rgb = (u8, u8, u8);
const PANEL: Rgb = (0x0b, 0x0b, 0x0c);
const HERO: Rgb = (0x05, 0x05, 0x05);
const LINE: Rgb = (0x1e, 0x1e, 0x21);
const TEXT: Rgb = (0xf2, 0xf2, 0xf3);
const MUTED: Rgb = (0x9a, 0x9a, 0xa2);
const DANGER: Rgb = (0xe5, 0x48, 0x4d);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Install,
    Update,
    Uninstall,
    Working,
    Done,
    Removed,
    Failed,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hit {
    Minimize,
    Close,
    Desktop,
    StartMenu,
    Launch,
    RemoveData,
    Primary,
    Secondary,
}

/// What the window must do after an input or a tick.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Command {
    None,
    Minimize,
    Close,
    Install,
    Uninstall,
    OpenAndClose,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Job {
    Install,
    Update,
    Uninstall,
}

#[derive(Clone, Copy)]
struct Area {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl Area {
    fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

pub struct Ui {
    s: &'static Strings,
    fonts: Fonts,
    pub screen: Screen,
    pub desktop: bool,
    pub start_menu: bool,
    pub launch: bool,
    pub remove_data: bool,
    pub job: Job,
    /// The setup was opened as the uninstaller: there is no screen to go back to.
    uninstaller: bool,
    installed: bool,
    pub reduced_motion: bool,
    pub hover: Option<Hit>,
    focus: Option<Hit>,
    status: String,
    target: f32,
    shown: f32,
    finished: Option<Result<(), String>>,
    clock: f32,
    since: f32,
    knobs: [f32; 4],
    opened: bool,
}

struct Fonts {
    regular: FontRef<'static>,
    medium: FontRef<'static>,
    bold: FontRef<'static>,
}

#[derive(Clone, Copy)]
enum Weight {
    Regular,
    Medium,
    Bold,
}

impl Fonts {
    fn load() -> Self {
        macro_rules! font {
            ($file:literal) => {
                FontRef::try_from_slice(include_bytes!(concat!("../../ui/renderer/assets/", $file))).expect("embedded font")
            };
        }
        Self {
            regular: font!("DMSans-Regular-Dvt-avFb.ttf"),
            medium: font!("DMSans-Medium-BjjbzgJR.ttf"),
            bold: font!("DMSans-Bold-DRMr3LYH.ttf"),
        }
    }

    fn get(&self, weight: Weight) -> &FontRef<'static> {
        match weight {
            Weight::Regular => &self.regular,
            Weight::Medium => &self.medium,
            Weight::Bold => &self.bold,
        }
    }
}

fn ease(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

impl Ui {
    pub fn new(s: &'static Strings, installed: bool, uninstaller: bool) -> Self {
        let screen = match (uninstaller, installed) {
            (true, _) => Screen::Uninstall,
            (_, true) => Screen::Update,
            _ => Screen::Install,
        };
        Self {
            s,
            fonts: Fonts::load(),
            screen,
            desktop: true,
            start_menu: true,
            launch: true,
            remove_data: false,
            job: if installed { Job::Update } else { Job::Install },
            uninstaller,
            installed,
            reduced_motion: false,
            hover: None,
            focus: None,
            status: String::new(),
            target: 0.0,
            shown: 0.0,
            finished: None,
            clock: 0.0,
            since: 0.0,
            knobs: [1.0, 1.0, 1.0, 0.0],
            opened: false,
        }
    }

    fn go(&mut self, screen: Screen) {
        self.screen = screen;
        self.since = self.clock;
        self.focus = None;
        self.hover = None;
    }

    /// Switches to the progress screen; the caller starts the worker.
    pub fn begin(&mut self, job: Job) {
        self.job = job;
        self.status = self.s.stopping.to_owned();
        self.target = 0.0;
        self.shown = 0.0;
        self.finished = None;
        self.go(Screen::Working);
    }

    pub fn progress(&mut self, percent: f32, status: &str) {
        self.target = percent.clamp(0.0, 100.0);
        self.status = status.to_owned();
    }

    pub fn finish(&mut self, result: Result<(), String>) {
        if result.is_ok() {
            self.target = 100.0;
        }
        self.finished = Some(result);
    }

    pub fn is_busy(&self) -> bool {
        self.screen == Screen::Working
    }

    /// Advances animations. The bar catches up with the real progress, so a
    /// fast install still reads as movement instead of a jump.
    pub fn tick(&mut self, dt: f32) -> Command {
        self.clock += dt;
        for (knob, on) in self.knobs.iter_mut().zip([self.desktop, self.start_menu, self.launch, self.remove_data]) {
            let goal = f32::from(u8::from(on));
            *knob = if self.reduced_motion { goal } else { *knob + (goal - *knob) * (dt * 18.0).min(1.0) };
        }
        if self.screen == Screen::Working {
            self.shown = if self.reduced_motion { self.target } else { (self.shown + dt * 110.0).min(self.target) };
            match self.finished.take() {
                Some(Err(message)) => {
                    self.status = message;
                    self.go(Screen::Failed);
                }
                Some(Ok(())) if self.shown >= 100.0 => {
                    self.go(if self.job == Job::Uninstall { Screen::Removed } else { Screen::Done });
                }
                pending => self.finished = pending,
            }
        }
        if self.screen == Screen::Done && self.launch && !self.opened && self.clock - self.since >= OPENING_HOLD {
            self.opened = true;
            return Command::OpenAndClose;
        }
        Command::None
    }

    // ---------------------------------------------------------------- layout

    fn primary_label(&self) -> Option<&'static str> {
        Some(match self.screen {
            Screen::Install => self.s.install,
            Screen::Update => self.s.update,
            Screen::Uninstall => self.s.uninstall,
            Screen::Working => return None,
            Screen::Done if self.launch => return None,
            Screen::Done => self.s.open,
            Screen::Removed => self.s.close,
            Screen::Failed => self.s.retry,
        })
    }

    fn secondary_label(&self) -> Option<&'static str> {
        Some(match self.screen {
            Screen::Update => self.s.uninstall,
            Screen::Uninstall if self.uninstaller => self.s.cancel,
            Screen::Uninstall => self.s.back,
            Screen::Failed => self.s.close,
            Screen::Done if !self.launch => self.s.close,
            _ => return None,
        })
    }

    /// Everything that can be clicked, in keyboard order.
    fn targets(&self) -> Vec<(Hit, Area)> {
        let mut out = Vec::new();
        let row = |y: f32, h: f32| Area { x: LEFT - 12.0, y, w: RIGHT - LEFT + 24.0, h };
        match self.screen {
            Screen::Install | Screen::Update => {
                out.push((Hit::Desktop, row(168.0, 46.0)));
                out.push((Hit::StartMenu, row(214.0, 46.0)));
                out.push((Hit::Launch, row(260.0, 46.0)));
            }
            Screen::Uninstall => out.push((Hit::RemoveData, row(172.0, 68.0))),
            _ => {}
        }
        let secondary = self.secondary_label().is_some();
        let gap = 12.0;
        let half = (RIGHT - LEFT - gap) / 2.0;
        if self.primary_label().is_some() {
            let w = if secondary { half } else { RIGHT - LEFT };
            out.push((Hit::Primary, Area { x: RIGHT - w, y: 348.0, w, h: 48.0 }));
        }
        if secondary {
            out.push((Hit::Secondary, Area { x: LEFT, y: 348.0, w: half, h: 48.0 }));
        }
        out.push((Hit::Minimize, Area { x: WIDTH - 88.0, y: 0.0, w: 44.0, h: 40.0 }));
        if !self.is_busy() {
            out.push((Hit::Close, Area { x: WIDTH - 44.0, y: 0.0, w: 44.0, h: 40.0 }));
        }
        out
    }

    /// `x`/`y` in logical pixels.
    pub fn hit(&self, x: f32, y: f32) -> Option<Hit> {
        self.targets().into_iter().find(|(_, area)| area.contains(x, y)).map(|(hit, _)| hit)
    }

    // ----------------------------------------------------------------- input

    pub fn activate(&mut self, hit: Hit) -> Command {
        match hit {
            Hit::Minimize => return Command::Minimize,
            Hit::Close => return Command::Close,
            Hit::Desktop => self.desktop = !self.desktop,
            Hit::StartMenu => self.start_menu = !self.start_menu,
            Hit::Launch => self.launch = !self.launch,
            Hit::RemoveData => self.remove_data = !self.remove_data,
            Hit::Primary => {
                return match self.screen {
                    Screen::Install | Screen::Update => Command::Install,
                    Screen::Uninstall => Command::Uninstall,
                    Screen::Failed if self.job == Job::Uninstall => Command::Uninstall,
                    Screen::Failed => Command::Install,
                    Screen::Done => Command::OpenAndClose,
                    Screen::Removed => Command::Close,
                    Screen::Working => Command::None,
                }
            }
            Hit::Secondary => match self.screen {
                Screen::Update => self.go(Screen::Uninstall),
                Screen::Uninstall if !self.uninstaller => {
                    self.remove_data = false;
                    self.go(if self.installed { Screen::Update } else { Screen::Install });
                }
                _ => return Command::Close,
            },
        }
        Command::None
    }

    pub fn focus_next(&mut self, backwards: bool) {
        let hits: Vec<Hit> = self.targets().into_iter().map(|(hit, _)| hit).collect();
        let count = hits.len();
        let current = self.focus.and_then(|f| hits.iter().position(|h| *h == f));
        let next = match (current, backwards) {
            (None, false) => 0,
            (None, true) => count - 1,
            (Some(i), false) => (i + 1) % count,
            (Some(i), true) => (i + count - 1) % count,
        };
        self.focus = Some(hits[next]);
    }

    /// Enter falls back to the main button; Space needs a focused control.
    pub fn press(&mut self, enter: bool) -> Command {
        match self.focus {
            Some(hit) => self.activate(hit),
            None if enter && self.primary_label().is_some() => self.activate(Hit::Primary),
            None => Command::None,
        }
    }

    // --------------------------------------------------------------- drawing

    pub fn render(&self, scale: f32) -> Pixmap {
        let size = |v: f32| (v * scale).round().max(1.0) as u32;
        let mut c = Canvas { pixmap: Pixmap::new(size(WIDTH), size(HEIGHT)).expect("canvas"), scale, fonts: &self.fonts, alpha: 1.0, dy: 0.0 };
        c.pixmap.fill(color(PANEL, 1.0));
        self.draw_hero(&mut c);

        let t = if self.reduced_motion { 1.0 } else { ease((self.clock - self.since) / TRANSITION) };
        c.alpha = if self.clock == 0.0 { 1.0 } else { t };
        c.dy = if self.clock == 0.0 { 0.0 } else { (1.0 - t) * 10.0 };
        self.draw_content(&mut c);
        c.alpha = 1.0;
        c.dy = 0.0;
        self.draw_window_buttons(&mut c);
        c.stroke(&round_rect(Area { x: 0.5, y: 0.5, w: WIDTH - 1.0, h: HEIGHT - 1.0 }, 0.0), LINE, 1.0, 1.0);
        c.pixmap
    }

    fn draw_hero(&self, c: &mut Canvas) {
        c.fill(&rect_path(Area { x: 0.0, y: 0.0, w: HERO_W, h: HEIGHT }), HERO, 1.0);
        c.fill(&rect_path(Area { x: HERO_W, y: 0.0, w: 1.0, h: HEIGHT }), LINE, 1.0);

        // The logo is the progress indicator: an outline that fills with light.
        let level = match self.screen {
            Screen::Working => self.shown / 100.0,
            Screen::Failed => 0.0,
            Screen::Removed | Screen::Uninstall => 0.0,
            _ => 1.0,
        };
        let level = if self.job == Job::Uninstall && self.screen == Screen::Working { 1.0 - level } else { level };
        let (bx, by, bw, bh) = logo::BOUNDS;
        let k = LOGO_W / bw;
        let (left, top) = (LOGO_CENTER.0 - LOGO_W / 2.0, LOGO_CENTER.1 - bh * k / 2.0);
        let place = Transform::from_row(k, 0.0, 0.0, k, left - bx * k, top - by * k);
        let path = logo::path().transform(place).expect("logo");

        let glow = 0.035 + 0.075 * level;
        c.radial_glow(LOGO_CENTER, 230.0, glow);
        c.fill(&path, TEXT, 0.07);
        c.stroke(&path, TEXT, 0.22, 1.0);
        if level > 0.0 {
            let surface = top + bh * k * (1.0 - level);
            let wave = if self.screen == Screen::Working && !self.reduced_motion { 3.5 } else { 0.0 };
            c.fill_below(&path, surface, wave, self.clock * 5.0);
        }
        // A slow glint crosses the finished logo.
        if level >= 1.0 && !self.reduced_motion {
            let phase = (self.clock % 5.0) / 1.4;
            if phase < 1.0 {
                c.glint(&path, left - 60.0 + phase * (LOGO_W + 120.0));
            }
        }
        c.text(&format!("v{VERSION}"), 24.0, HEIGHT - 24.0, 12.0, Weight::Regular, MUTED, 0.8);
    }

    fn draw_content(&self, c: &mut Canvas) {
        let s = self.s;
        let sub = |text: &str| text.replace("{v}", VERSION);
        match self.screen {
            Screen::Install | Screen::Update => {
                let update = self.screen == Screen::Update;
                c.heading(if update { s.update_title } else { s.install_title }, &sub(if update { s.update_sub } else { s.install_sub }), 92.0);
                self.toggle(c, Hit::Desktop, s.desktop, None, 0);
                self.toggle(c, Hit::StartMenu, s.start_menu, None, 1);
                self.toggle(c, Hit::Launch, s.launch, None, 2);
            }
            Screen::Uninstall => {
                c.heading(s.uninstall_title, s.uninstall_sub, 92.0);
                self.toggle(c, Hit::RemoveData, s.uninstall_data, Some(s.uninstall_data_hint), 3);
            }
            Screen::Working => {
                let title = match self.job {
                    Job::Install => s.installing,
                    Job::Update => s.updating,
                    Job::Uninstall => s.removing,
                };
                c.heading(title, &self.status, 178.0);
                let bar = Area { x: LEFT, y: 236.0, w: RIGHT - LEFT, h: 4.0 };
                c.fill(&round_rect(bar, 2.0), LINE, 1.0);
                if self.shown > 0.0 {
                    c.fill(&round_rect(Area { w: (bar.w * self.shown / 100.0).max(4.0), ..bar }, 2.0), TEXT, 1.0);
                }
                let percent = format!("{:.0}%", self.shown.floor());
                let w = c.measure(&percent, 13.0, Weight::Medium);
                c.text(&percent, RIGHT - w, 178.0, 13.0, Weight::Medium, MUTED, 1.0);
            }
            Screen::Done => c.heading(s.done_title, &sub(if self.launch { s.done_opening } else { s.done_sub }), 178.0),
            Screen::Removed => c.heading(s.removed_title, s.removed_sub, 178.0),
            Screen::Failed => {
                c.heading(s.failed_title, "", 138.0);
                c.paragraph(&self.status, LEFT, 168.0, RIGHT - LEFT, 14.0, 21.0, 6);
            }
        }
        for (hit, area) in self.targets() {
            match hit {
                Hit::Primary => self.button(c, hit, area, self.primary_label().unwrap_or("")),
                Hit::Secondary => self.button(c, hit, area, self.secondary_label().unwrap_or("")),
                _ => {}
            }
        }
    }

    fn area(&self, hit: Hit) -> Option<Area> {
        self.targets().into_iter().find(|(h, _)| *h == hit).map(|(_, a)| a)
    }

    fn toggle(&self, c: &mut Canvas, hit: Hit, label: &str, hint: Option<&str>, knob: usize) {
        let Some(area) = self.area(hit) else { return };
        if self.hover == Some(hit) {
            c.fill(&round_rect(area, 10.0), TEXT, 0.045);
        }
        let center = area.y + area.h / 2.0;
        match hint {
            Some(hint) => {
                c.text(label, LEFT, center - 4.0, 15.0, Weight::Medium, TEXT, 1.0);
                c.text_fit(hint, LEFT, center + 16.0, RIGHT - LEFT - 58.0, 13.0, MUTED);
            }
            None => c.text(label, LEFT, center + 5.0, 15.0, Weight::Regular, TEXT, 0.95),
        }
        let on = ease(self.knobs[knob].clamp(0.0, 1.0));
        let accent = if hit == Hit::RemoveData { DANGER } else { TEXT };
        let track = Area { x: RIGHT - 38.0, y: center - 11.0, w: 38.0, h: 22.0 };
        c.fill(&round_rect(track, 11.0), (0x2d, 0x2d, 0x31), 1.0);
        c.fill(&round_rect(track, 11.0), accent, on);
        let x = track.x + 11.0 + 16.0 * on;
        let dark = hit != Hit::RemoveData;
        c.circle(x, center, 8.0, MUTED, 1.0 - on);
        c.circle(x, center, 8.0, if dark { PANEL } else { TEXT }, on);
        self.focus_ring(c, hit, area, 10.0);
    }

    fn button(&self, c: &mut Canvas, hit: Hit, area: Area, label: &str) {
        let hovered = self.hover == Some(hit);
        let shape = round_rect(area, 12.0);
        let ink = if hit == Hit::Secondary {
            c.fill(&shape, TEXT, if hovered { 0.12 } else { 0.07 });
            TEXT
        } else if self.screen == Screen::Uninstall {
            c.fill(&shape, DANGER, if hovered { 0.88 } else { 1.0 });
            (0xff, 0xff, 0xff)
        } else {
            c.fill(&shape, TEXT, if hovered { 0.88 } else { 1.0 });
            PANEL
        };
        let w = c.measure(label, 15.0, Weight::Medium);
        c.text(label, area.x + (area.w - w) / 2.0, area.y + area.h / 2.0 + 5.2, 15.0, Weight::Medium, ink, 1.0);
        self.focus_ring(c, hit, area, 12.0);
    }

    fn focus_ring(&self, c: &mut Canvas, hit: Hit, area: Area, radius: f32) {
        if self.focus == Some(hit) {
            let ring = Area { x: area.x - 3.0, y: area.y - 3.0, w: area.w + 6.0, h: area.h + 6.0 };
            c.stroke(&round_rect(ring, radius + 3.0), TEXT, 0.7, 1.5);
        }
    }

    fn draw_window_buttons(&self, c: &mut Canvas) {
        for (hit, area) in self.targets() {
            if !matches!(hit, Hit::Minimize | Hit::Close) {
                continue;
            }
            let hovered = self.hover == Some(hit);
            if hovered {
                c.fill(&rect_path(area), if hit == Hit::Close { DANGER } else { TEXT }, if hit == Hit::Close { 1.0 } else { 0.08 });
            }
            let (x, y, r) = (area.x + area.w / 2.0, area.y + area.h / 2.0, 4.5);
            let mut path = PathBuilder::new();
            path.move_to(x - r, if hit == Hit::Close { y - r } else { y });
            path.line_to(x + r, if hit == Hit::Close { y + r } else { y });
            if hit == Hit::Close {
                path.move_to(x + r, y - r);
                path.line_to(x - r, y + r);
            }
            c.stroke(&path.finish().expect("icon"), if hovered { TEXT } else { MUTED }, 1.0, 1.3);
            self.focus_ring(c, hit, Area { x: area.x + 6.0, y: area.y + 6.0, w: area.w - 12.0, h: area.h - 12.0 }, 6.0);
        }
    }
}

// ------------------------------------------------------------------- canvas

struct Canvas<'a> {
    pixmap: Pixmap,
    scale: f32,
    fonts: &'a Fonts,
    /// Applied to everything drawn (screen transitions).
    alpha: f32,
    dy: f32,
}

fn color((r, g, b): Rgb, alpha: f32) -> Color {
    let channel = |v: u8| f32::from(v) / 255.0;
    Color::from_rgba(channel(r), channel(g), channel(b), alpha.clamp(0.0, 1.0)).expect("color")
}

fn rect_path(a: Area) -> Path {
    PathBuilder::from_rect(Rect::from_xywh(a.x, a.y, a.w, a.h).expect("rect"))
}

fn round_rect(a: Area, radius: f32) -> Path {
    let r = radius.min(a.w / 2.0).min(a.h / 2.0);
    if r <= 0.0 {
        return rect_path(a);
    }
    let (x0, y0, x1, y1) = (a.x, a.y, a.x + a.w, a.y + a.h);
    let k = r * 0.447_715;
    let mut p = PathBuilder::new();
    p.move_to(x0 + r, y0);
    p.line_to(x1 - r, y0);
    p.cubic_to(x1 - k, y0, x1, y0 + k, x1, y0 + r);
    p.line_to(x1, y1 - r);
    p.cubic_to(x1, y1 - k, x1 - k, y1, x1 - r, y1);
    p.line_to(x0 + r, y1);
    p.cubic_to(x0 + k, y1, x0, y1 - k, x0, y1 - r);
    p.line_to(x0, y0 + r);
    p.cubic_to(x0, y0 + k, x0 + k, y0, x0 + r, y0);
    p.close();
    p.finish().expect("round rect")
}

impl Canvas<'_> {
    fn transform(&self) -> Transform {
        Transform::from_translate(0.0, self.dy).post_scale(self.scale, self.scale)
    }

    fn paint(&self, rgb: Rgb, alpha: f32) -> Paint<'static> {
        let mut paint = Paint { anti_alias: true, ..Paint::default() };
        paint.set_color(color(rgb, alpha * self.alpha));
        paint
    }

    fn fill(&mut self, path: &Path, rgb: Rgb, alpha: f32) {
        let (paint, transform) = (self.paint(rgb, alpha), self.transform());
        self.pixmap.fill_path(path, &paint, FillRule::Winding, transform, None);
    }

    fn stroke(&mut self, path: &Path, rgb: Rgb, alpha: f32, width: f32) {
        let (paint, transform) = (self.paint(rgb, alpha), self.transform());
        let stroke = Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
        self.pixmap.stroke_path(path, &paint, &stroke, transform, None);
    }

    fn circle(&mut self, x: f32, y: f32, r: f32, rgb: Rgb, alpha: f32) {
        if alpha > 0.0 {
            self.fill(&PathBuilder::from_circle(x, y, r).expect("circle"), rgb, alpha);
        }
    }

    fn radial_glow(&mut self, (x, y): (f32, f32), radius: f32, alpha: f32) {
        let stops = vec![GradientStop::new(0.0, color(TEXT, alpha)), GradientStop::new(1.0, color(TEXT, 0.0))];
        let center = Point::from_xy(x, y);
        let Some(shader) = RadialGradient::new(center, 0.0, center, radius, stops, SpreadMode::Pad, Transform::identity()) else { return };
        let paint = Paint { shader, ..Paint::default() };
        let area = rect_path(Area { x: 0.0, y: 0.0, w: HERO_W, h: HEIGHT });
        let transform = self.transform();
        self.pixmap.fill_path(&area, &paint, FillRule::Winding, transform, None);
    }

    fn mask(&self, path: &Path) -> Mask {
        let mut mask = Mask::new(self.pixmap.width(), self.pixmap.height()).expect("mask");
        mask.fill_path(path, FillRule::Winding, true, self.transform());
        mask
    }

    /// Fills `path` below a moving surface at `y`.
    fn fill_below(&mut self, path: &Path, y: f32, wave: f32, phase: f32) {
        let mut liquid = PathBuilder::new();
        liquid.move_to(0.0, HEIGHT);
        for i in 0..=40 {
            let x = HERO_W * i as f32 / 40.0;
            liquid.line_to(x, y + wave * (x * 0.045 + phase).sin());
        }
        liquid.line_to(HERO_W, HEIGHT);
        liquid.close();
        let mask = self.mask(path);
        let (paint, transform) = (self.paint(TEXT, 1.0), self.transform());
        self.pixmap.fill_path(&liquid.finish().expect("liquid"), &paint, FillRule::Winding, transform, Some(&mask));
    }

    /// A soft diagonal shade moving across the (already white) logo.
    fn glint(&mut self, path: &Path, x: f32) {
        let stops = vec![
            GradientStop::new(0.0, color(HERO, 0.0)),
            GradientStop::new(0.5, color(HERO, 0.45)),
            GradientStop::new(1.0, color(HERO, 0.0)),
        ];
        let (from, to) = (Point::from_xy(x - 34.0, 0.0), Point::from_xy(x + 34.0, 24.0));
        let Some(shader) = LinearGradient::new(from, to, stops, SpreadMode::Pad, Transform::identity()) else { return };
        let paint = Paint { shader, anti_alias: true, ..Paint::default() };
        let transform = self.transform();
        self.pixmap.fill_path(path, &paint, FillRule::Winding, transform, None);
    }

    // ----------------------------------------------------------------- text

    fn measure(&self, text: &str, size: f32, weight: Weight) -> f32 {
        let font = self.fonts.get(weight).as_scaled(PxScale::from(size * self.scale * PX_PER_EM));
        let mut previous = None;
        let mut width = 0.0;
        for ch in text.chars() {
            let id = font.glyph_id(ch);
            if let Some(p) = previous {
                width += font.kern(p, id);
            }
            width += font.h_advance(id);
            previous = Some(id);
        }
        width / self.scale
    }

    /// `y` is the baseline.
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, text: &str, x: f32, y: f32, size: f32, weight: Weight, rgb: Rgb, alpha: f32) {
        let font = self.fonts.get(weight);
        let scale = PxScale::from(size * self.scale * PX_PER_EM);
        let scaled = font.as_scaled(scale);
        let mut pen = x * self.scale;
        let baseline = ((y + self.dy) * self.scale).round();
        let alpha = (alpha * self.alpha).clamp(0.0, 1.0);
        let (width, height) = (self.pixmap.width() as i32, self.pixmap.height() as i32);
        let pixels = self.pixmap.pixels_mut();
        let mut previous = None;
        for ch in text.chars() {
            let id = scaled.glyph_id(ch);
            if let Some(p) = previous {
                pen += scaled.kern(p, id);
            }
            let glyph = id.with_scale_and_position(scale, ab_glyph::point(pen, baseline));
            if let Some(outline) = font.outline_glyph(glyph) {
                let bounds = outline.px_bounds();
                outline.draw(|gx, gy, coverage| {
                    let (px, py) = (bounds.min.x as i32 + gx as i32, bounds.min.y as i32 + gy as i32);
                    if px < 0 || py < 0 || px >= width || py >= height {
                        return;
                    }
                    let pixel = &mut pixels[(py * width + px) as usize];
                    // The canvas is opaque, so plain interpolation is exact.
                    let a = coverage.min(1.0) * alpha;
                    let mix = |to: u8, from: u8| (f32::from(from) + (f32::from(to) - f32::from(from)) * a).round() as u8;
                    let (r, g, b) = (mix(rgb.0, pixel.red()), mix(rgb.1, pixel.green()), mix(rgb.2, pixel.blue()));
                    *pixel = PremultipliedColorU8::from_rgba(r, g, b, 255).unwrap_or(*pixel);
                });
            }
            pen += scaled.h_advance(id);
            previous = Some(id);
        }
    }

    /// Splits `text` into lines no wider than `width`.
    fn wrap(&self, text: &str, width: f32, size: f32) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        let mut line = String::new();
        for word in text.split_whitespace() {
            let candidate = if line.is_empty() { word.to_owned() } else { format!("{line} {word}") };
            if self.measure(&candidate, size, Weight::Regular) <= width {
                line = candidate;
                continue;
            }
            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
            // A path can be wider than the column: break it by characters.
            for ch in word.chars() {
                if !line.is_empty() && self.measure(&format!("{line}{ch}"), size, Weight::Regular) > width {
                    lines.push(std::mem::take(&mut line));
                }
                line.push(ch);
            }
        }
        if !line.is_empty() {
            lines.push(line);
        }
        lines
    }

    #[allow(clippy::too_many_arguments)]
    fn paragraph(&mut self, text: &str, x: f32, y: f32, width: f32, size: f32, leading: f32, max: usize) {
        for (i, line) in self.wrap(text, width, size).iter().take(max).enumerate() {
            self.text(line, x, y + leading * i as f32, size, Weight::Regular, MUTED, 1.0);
        }
    }

    fn text_fit(&mut self, text: &str, x: f32, y: f32, width: f32, size: f32, rgb: Rgb) {
        let natural = self.measure(text, size, Weight::Regular);
        let size = if natural > width { size * width / natural } else { size };
        self.text(text, x, y, size, Weight::Regular, rgb, 1.0);
    }

    fn heading(&mut self, title: &str, sub: &str, y: f32) {
        self.text(title, LEFT, y, 26.0, Weight::Bold, TEXT, 1.0);
        self.text_fit(sub, LEFT, y + 28.0, RIGHT - LEFT, 14.5, MUTED);
    }
}

/// ab_glyph scales by line height (ascent - descent), not by em; DM Sans is
/// 1.302 em tall.
const PX_PER_EM: f32 = 1.302;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::strings::{strings, Lang};

    fn ui(installed: bool) -> Ui {
        Ui::new(strings(Lang::PtBr), installed, false)
    }

    fn run(ui: &mut Ui, seconds: f32) -> Command {
        let mut last = Command::None;
        for _ in 0..(seconds * 60.0) as u32 {
            match ui.tick(1.0 / 60.0) {
                Command::None => {}
                other => last = other,
            }
        }
        last
    }

    #[test]
    fn install_flow_opens_the_launcher_once() {
        let mut ui = ui(false);
        assert_eq!(ui.press(true), Command::Install);
        ui.begin(Job::Install);
        assert_eq!(ui.hit(WIDTH - 10.0, 10.0), None, "cannot close while working");
        ui.progress(60.0, "x");
        run(&mut ui, 1.0);
        assert_eq!(ui.screen, Screen::Working);
        ui.finish(Ok(()));
        assert_eq!(run(&mut ui, 3.0), Command::OpenAndClose);
        assert_eq!(ui.screen, Screen::Done);
        assert_eq!(run(&mut ui, 3.0), Command::None);
    }

    #[test]
    fn uninstall_asks_first_and_keeps_data_by_default() {
        let mut ui = ui(true);
        assert_eq!(ui.screen, Screen::Update);
        assert_eq!(ui.activate(Hit::Secondary), Command::None);
        assert_eq!(ui.screen, Screen::Uninstall);
        assert!(!ui.remove_data);
        ui.activate(Hit::RemoveData);
        ui.activate(Hit::Secondary);
        assert!(ui.screen == Screen::Update && !ui.remove_data);
    }

    #[test]
    fn failure_shows_the_message_and_retries() {
        let mut ui = ui(true);
        ui.begin(Job::Update);
        ui.finish(Err("disk full".into()));
        run(&mut ui, 0.1);
        assert_eq!(ui.screen, Screen::Failed);
        assert_eq!(ui.press(true), Command::Install);
    }

    #[test]
    fn keyboard_reaches_every_control() {
        let mut ui = ui(true);
        let count = ui.targets().len();
        let mut seen = Vec::new();
        for _ in 0..count {
            ui.focus_next(false);
            seen.push(ui.focus.unwrap());
        }
        assert_eq!(seen, ui.targets().iter().map(|(h, _)| *h).collect::<Vec<_>>());
        ui.focus_next(false);
        ui.press(false);
        assert!(!ui.desktop);
    }

    #[test]
    fn texts_fit_their_column() {
        for lang in [Lang::PtBr, Lang::Es, Lang::En] {
            let ui = Ui::new(strings(lang), true, false);
            let c = Canvas { pixmap: Pixmap::new(1, 1).unwrap(), scale: 1.0, fonts: &ui.fonts, alpha: 1.0, dy: 0.0 };
            let s = strings(lang);
            for title in [s.install_title, s.update_title, s.uninstall_title, s.removed_title, s.failed_title, s.done_title, s.updating, s.removing] {
                assert!(c.measure(title, 26.0, Weight::Bold) <= RIGHT - LEFT, "{title}");
            }
            for sub in [s.install_sub, s.update_sub, s.uninstall_sub, s.removed_sub, s.done_sub, s.done_opening, s.deleting] {
                assert!(c.measure(sub, 14.5, Weight::Regular) <= (RIGHT - LEFT) * 1.06, "{sub}");
            }
            for button in [s.install, s.update, s.uninstall, s.back, s.cancel, s.close, s.open, s.retry] {
                assert!(c.measure(button, 15.0, Weight::Medium) <= 160.0, "{button}");
            }
        }
    }

    /// `GUGU_PREVIEW_DIR=out cargo test previews` writes every screen as PNG.
    #[test]
    fn previews() {
        let Some(dir) = std::env::var_os("GUGU_PREVIEW_DIR").map(std::path::PathBuf::from) else { return };
        let save = |ui: &Ui, name: &str, scale: f32| ui.render(scale).save_png(dir.join(format!("{name}.png"))).unwrap();
        let mut u = ui(false);
        u.hover = Some(Hit::StartMenu);
        save(&u, "1-install", 2.0);
        save(&u, "1-install-small", 1.0);
        let mut u = ui(true);
        u.launch = false;
        run(&mut u, 0.55);
        u.focus_next(true);
        u.focus_next(true);
        save(&u, "2-update", 2.0);
        u.begin(Job::Update);
        u.progress(62.0, strings(Lang::PtBr).copying);
        run(&mut u, 0.9);
        save(&u, "3-working", 2.0);
        u.launch = true;
        u.finish(Ok(()));
        run(&mut u, 0.9);
        save(&u, "4-done", 2.0);
        let mut u = ui(true);
        u.activate(Hit::Secondary);
        u.activate(Hit::RemoveData);
        run(&mut u, 0.5);
        save(&u, "5-uninstall", 2.0);
        u.begin(Job::Update);
        u.finish(Err(r"Não foi possível gravar C:\Users\Gustavo\AppData\Local\GuguClient\GuguClient.exe: Acesso negado. (os error 5)".into()));
        run(&mut u, 0.5);
        save(&u, "6-failed", 2.0);
    }
}
