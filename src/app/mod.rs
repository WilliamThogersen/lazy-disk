mod explore;
mod jobs;
mod window;

pub use explore::{Explore, Stats, Target};
pub use jobs::Scanning;

use crate::chart::{Piece, Segment};
use crate::platform::{self, assets::LazyAssets};
use crate::scan::{self, Id, store};
use crate::ui::chart::Hit;
use crate::ui::{self, Palette};
use crate::volumes;
use gpui_kit::component::{Theme, ThemeMode, h_flex, v_flex};
use gpui_kit::{
    AnyElement, AnyWindowHandle, App, AppContext as _, Bounds, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement, KeyBinding, Menu, MenuItem, ParentElement as _, Pixels, Point,
    Render, Size, Styled, Subscription, TitlebarOptions, Window, WindowBounds, WindowOptions, actions, div, point, px, size,
};
use std::f32::consts::TAU;
use std::path::{Path, PathBuf};

actions!(lazy_disk, [Quit, Back, Forward, Up, Rescan, OpenFolder, OpenSettings]);

const MAX_FOLDERS: usize = 6;
const COMPACT_W: f32 = 640.0;
const LARGE_W: f32 = 1180.0;
const LARGE_H: f32 = 800.0;
const ROW_H: f32 = 61.0;
const COMPACT_CHROME: f32 = 92.0;
const COMPACT_MIN_H: f32 = 196.0;

#[derive(Clone)]
pub struct Place {
    pub target: Target,
    pub saved: Option<store::Meta>,
}

pub enum Screen {
    Home,
    Scanning(Scanning),
    Explore(Box<Explore>),
}

#[derive(Clone, Copy, PartialEq)]
enum Frame {
    Compact(usize),
    Large,
}

pub struct LazyDisk {
    pub screen: Screen,
    pub places: Vec<Place>,
    pub notice: Option<String>,
    store: Option<PathBuf>,
    kept: Vec<Explore>,
    focus: FocusHandle,
    frame: Option<Frame>,
    activation: Option<Subscription>,
}

pub fn run(first: Option<PathBuf>) {
    gpui_kit::application().with_assets(LazyAssets).run(move |cx| {
        gpui_kit::init(cx);
        Theme::change(ThemeMode::Dark, None, cx);
        cx.on_action(|_: &Quit, cx| cx.quit());
        cx.on_action(|_: &OpenSettings, cx| open_settings(cx));
        cx.bind_keys([
            KeyBinding::new("cmd-q", Quit, None),
            KeyBinding::new("cmd-[", Back, None),
            KeyBinding::new("cmd-left", Back, None),
            KeyBinding::new("cmd-]", Forward, None),
            KeyBinding::new("cmd-right", Forward, None),
            KeyBinding::new("escape", Up, None),
            KeyBinding::new("backspace", Up, None),
            KeyBinding::new("cmd-up", Up, None),
            KeyBinding::new("cmd-r", Rescan, None),
            KeyBinding::new("cmd-o", OpenFolder, None),
            KeyBinding::new("cmd-,", OpenSettings, None),
        ]);
        cx.set_menus(menus());
        let bounds = Bounds::centered(None, size(px(COMPACT_W), px(COMPACT_MIN_H)), cx);
        let opened = gpui_kit::open_window(window::options(bounds), cx, |window, cx| {
            let view = cx.new(LazyDisk::new);
            view.update(cx, |app, cx| app.attach(first, window, cx));
            view
        });
        let Ok(main) = opened else {
            cx.quit();
            return;
        };
        cx.set_global(MainWindow(main.0.window_id()));
        cx.on_window_closed(|cx, closed| {
            if cx.try_global::<MainWindow>().is_some_and(|main| main.0 == closed) {
                cx.quit();
            }
        })
        .detach();
        cx.activate(true);
    });
}

fn menus() -> Vec<Menu> {
    let menu = |name: &'static str, items: Vec<MenuItem>| Menu { name: name.into(), items, disabled: false };
    vec![
        menu("Lazy Disk", vec![MenuItem::action("Settings…", OpenSettings), MenuItem::separator(), MenuItem::action("Quit Lazy Disk", Quit)]),
        menu("File", vec![MenuItem::action("Scan Folder…", OpenFolder), MenuItem::action("Scan Again", Rescan)]),
        menu("Go", vec![MenuItem::action("Back", Back), MenuItem::action("Forward", Forward), MenuItem::action("Enclosing Folder", Up)]),
    ]
}

struct MainWindow(gpui_kit::WindowId);

impl gpui_kit::Global for MainWindow {}

fn reopen(view: &Entity<LazyDisk>, old: AnyWindowHandle, bounds: Bounds<Pixels>, cx: &mut App) {
    let opened = gpui_kit::open_window(window::options(bounds), cx, |window, cx| {
        view.update(cx, |app, cx| app.adopt(window, cx));
        view.clone()
    });
    if let Ok((handle, _)) = opened {
        cx.set_global(MainWindow(handle.window_id()));
        let _ = old.update(cx, |_, window, _| window.remove_window());
    }
}

struct SettingsWindow(Option<gpui_kit::AnyWindowHandle>);

impl gpui_kit::Global for SettingsWindow {}

fn open_settings(cx: &mut gpui_kit::App) {
    let existing = cx.try_global::<SettingsWindow>().and_then(|open| open.0);
    if existing.is_some_and(|handle| handle.update(cx, |_, window, _| window.activate_window()).is_ok()) {
        return;
    }
    let bounds = Bounds::centered(None, size(px(ui::settings::WIDTH), px(ui::settings::HEIGHT)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions { title: Some("Settings".into()), appears_transparent: true, traffic_light_position: Some(point(px(16.), px(14.))) }),
        is_resizable: false,
        is_minimizable: false,
        ..Default::default()
    };
    let opened = gpui_kit::open_window(options, cx, |window, cx| cx.new(|cx| ui::settings::Settings::new(window, cx)));
    cx.set_global(SettingsWindow(opened.ok().map(|(handle, _)| handle)));
}

impl LazyDisk {
    fn new(cx: &mut Context<Self>) -> Self {
        let mut app = Self { screen: Screen::Home, places: Vec::new(), notice: None, store: store::dir(), kept: Vec::new(), focus: cx.focus_handle(), frame: None, activation: None };
        app.refresh_places();
        app
    }

    fn attach(&mut self, first: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        self.adopt(window, cx);
        if let Some(path) = first {
            self.scan_or_view(&path, window, cx);
        }
    }

    fn adopt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        self.activation = Some(cx.observe_window_activation(window, |app, window, cx| {
            if window.is_window_active() && matches!(app.screen, Screen::Home) {
                app.refresh_places();
                cx.notify();
            }
        }));
    }

    pub fn refresh_places(&mut self) {
        let volumes = volumes::list();
        let saved = self.store.as_deref().map_or_else(Vec::new, store::saved);
        let mut places: Vec<Place> = volumes
            .into_iter()
            .map(|volume| {
                let meta = saved.iter().find(|m| m.path == volume.mount).cloned();
                Place { target: Target { path: volume.mount.clone(), name: volume.name.clone(), volume: Some(volume) }, saved: meta }
            })
            .collect();
        let folders: Vec<Place> = saved
            .into_iter()
            .filter(|meta| !places.iter().any(|p| p.target.path == meta.path) && meta.path.is_dir())
            .take(MAX_FOLDERS)
            .map(|meta| Place { target: Target { path: meta.path.clone(), name: meta.name.clone(), volume: None }, saved: Some(meta) })
            .collect();
        places.extend(folders);
        self.places = places;
    }

    pub fn explore(&self) -> Option<&Explore> {
        match &self.screen {
            Screen::Explore(explore) => Some(explore),
            _ => None,
        }
    }

    fn explore_mut(&mut self) -> Option<&mut Explore> {
        match &mut self.screen {
            Screen::Explore(explore) => Some(explore),
            _ => None,
        }
    }

    fn with_explore(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Explore)) {
        if let Some(explore) = self.explore_mut() {
            change(explore);
            cx.notify();
        }
    }

    pub fn in_memory(&self, path: &Path) -> bool {
        self.explore().is_some_and(|e| e.target.path == path) || self.kept.iter().any(|e| e.target.path == path)
    }

    fn park(&mut self) {
        if let Screen::Explore(explore) = std::mem::replace(&mut self.screen, Screen::Home) {
            self.kept.retain(|e| e.target.path != explore.target.path);
            self.kept.insert(0, *explore);
            self.kept.truncate(jobs::KEPT);
        }
    }

    pub fn go_home(&mut self, cx: &mut Context<Self>) {
        self.park();
        self.refresh_places();
        cx.notify();
    }

    pub fn chart_hover(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(explore) = self.explore_mut() else { return };
        let hover = match explore.chart.hit(position) {
            Some(Hit::Segment(segment)) => Some(segment),
            Some(Hit::Center) => Some(Segment { id: explore.root, piece: Piece::Item, depth: 0, start: 0.0, end: TAU, hue: explore.layout().root_hue, file: false }),
            None => None,
        };
        if explore.set_hover(hover) {
            cx.notify();
        }
    }

    pub fn chart_leave(&mut self, cx: &mut Context<Self>) {
        self.with_explore(cx, |explore| {
            explore.set_hover(None);
        });
    }

    pub fn chart_click(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        self.with_explore(cx, |explore| match explore.chart.hit(position) {
            Some(Hit::Center) => explore.up(),
            Some(Hit::Segment(segment)) => explore.open(segment.id),
            None => {}
        });
    }

    pub fn chart_collect(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let hit = self.explore().and_then(|e| e.chart.hit(position));
        if let Some(Hit::Segment(segment)) = hit
            && segment.piece == Piece::Item
        {
            self.toggle_collect(segment.id, cx);
        }
    }

    pub fn legend_hover(&mut self, id: Id, hovered: bool, cx: &mut Context<Self>) {
        self.with_explore(cx, |explore| {
            if hovered {
                explore.highlight = Some(id);
            } else if explore.highlight == Some(id) {
                explore.highlight = None;
            }
        });
    }

    pub fn open(&mut self, id: Id, cx: &mut Context<Self>) {
        self.with_explore(cx, |explore| explore.open(id));
    }

    pub fn back(&mut self, cx: &mut Context<Self>) {
        self.with_explore(cx, Explore::back);
    }

    pub fn forward(&mut self, cx: &mut Context<Self>) {
        self.with_explore(cx, Explore::forward);
    }

    fn up(&mut self, cx: &mut Context<Self>) {
        if self.explore().is_some_and(|e| e.root == scan::ROOT) {
            self.go_home(cx);
            return;
        }
        self.with_explore(cx, Explore::up);
    }

    pub fn reveal(&self, id: Id) {
        if let Some(explore) = self.explore() {
            platform::reveal(&explore.tree.path(id));
        }
    }

    pub fn toggle_collect(&mut self, id: Id, cx: &mut Context<Self>) {
        self.with_explore(cx, |explore| {
            if explore.collected.contains(&id) {
                explore.uncollect(id);
            } else {
                explore.collect(id);
            }
        });
    }

    pub fn collect(&mut self, id: Id, cx: &mut Context<Self>) {
        self.with_explore(cx, |explore| explore.collect(id));
    }

    pub fn clear_collected(&mut self, cx: &mut Context<Self>) {
        self.with_explore(cx, |explore| explore.collected.clear());
    }

    fn fit_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let frame = if matches!(self.screen, Screen::Explore(_)) { Frame::Large } else { Frame::Compact(self.places.len().max(1)) };
        let Some(previous) = self.frame.replace(frame) else {
            window.resize(frame_size(frame));
            return;
        };
        if previous == frame {
            return;
        }
        if matches!(previous, Frame::Compact(_)) == matches!(frame, Frame::Compact(_)) {
            window.resize(frame_size(frame));
            return;
        }
        let bounds = window::around(window.bounds(), frame_size(frame), window.display(cx).map(|display| display.visible_bounds()));
        let (view, old) = (cx.entity(), window.window_handle());
        cx.defer(move |cx| reopen(&view, old, bounds, cx));
    }
}

fn frame_size(frame: Frame) -> Size<Pixels> {
    match frame {
        Frame::Large => size(px(LARGE_W), px(LARGE_H)),
        Frame::Compact(rows) => {
            let rows = f32::from(u16::try_from(rows).unwrap_or(u16::MAX));
            size(px(COMPACT_W), px((COMPACT_CHROME + rows * ROW_H).max(COMPACT_MIN_H)))
        }
    }
}

impl LazyDisk {
    fn render_explore(&self, cx: &mut Context<Self>) -> AnyElement {
        let side = v_flex().h_full().min_h_0().child(ui::legend::view(self, cx));
        v_flex()
            .size_full()
            .child(ui::topbar::view(self, cx))
            .child(h_flex().flex_1().min_h_0().child(div().flex_1().min_w_0().h_full().child(ui::chart::view(self, cx))).child(side))
            .child(ui::collector::view(self, cx))
            .into_any_element()
    }
}

impl Render for LazyDisk {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.fit_window(window, cx);
        let body = match &self.screen {
            Screen::Home => ui::home::view(self, cx),
            Screen::Scanning(scanning) => ui::scanning::view(scanning, cx),
            Screen::Explore(_) => self.render_explore(cx),
        };
        div()
            .size_full()
            .bg(Palette::canvas())
            .text_color(Palette::ink())
            .track_focus(&self.focus)
            .on_action(cx.listener(|app, _: &Back, _, cx| app.back(cx)))
            .on_action(cx.listener(|app, _: &Forward, _, cx| app.forward(cx)))
            .on_action(cx.listener(|app, _: &Up, _, cx| app.up(cx)))
            .on_action(cx.listener(|app, _: &Rescan, window, cx| app.rescan(window, cx)))
            .on_action(cx.listener(|_, _: &OpenFolder, window, cx| Self::pick_folder(window, cx)))
            .child(body)
    }
}
