use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;

use crate::apps::{discover, pins, Spec};
use crate::input::{contains, Field};
use crate::pty::PtySession;
use crate::theme::{Theme, WallpaperStyle};
use crate::wm::{chrome_hit, dock_buttons, icon_rect, Hit, Window};

pub struct App {
    pub running: bool,
    pub theme: Theme,
    pub wall: WallpaperStyle,
    pub show_icons: bool,
    pub windows: Vec<Window>,
    pub focused: Option<u32>,
    next_id: u32,
    cascade: u16,
    pub menu_open: bool,
    pub menu_sel: usize,
    pub runner_open: bool,
    pub runner: Field,
    pub term: Rect,
    pub desktop: Rect,
    pub panel: Rect,
    pub menubar: Rect,
    pub tick: u64,
    pub bounce: Option<(String, u8)>,
    pub catalog: Vec<Spec>,
    pub pins: Vec<(&'static str, &'static str, &'static str)>,
    pub mouse: Option<(u16, u16)>,
    pub mouse_down: bool,
    drag: Option<Drag>,
    resize: Option<Resize>,
}

struct Drag {
    id: u32,
    grab_x: i32,
    grab_y: i32,
}

struct Resize {
    id: u32,
    orig_w: u16,
    orig_h: u16,
    start_x: u16,
    start_y: u16,
}

impl App {
    pub fn new() -> Self {
        let catalog = discover();
        let pins = pins(&catalog);
        Self {
            running: true,
            theme: Theme::win95(),
            wall: WallpaperStyle::Teal,
            show_icons: true,
            windows: Vec::new(),
            focused: None,
            next_id: 1,
            cascade: 0,
            menu_open: false,
            menu_sel: 0,
            runner_open: false,
            runner: Field::default(),
            term: Rect::new(0, 0, 80, 24),
            desktop: Rect::new(0, 0, 80, 21),
            panel: Rect::new(0, 21, 80, 3),
            menubar: Rect::new(0, 0, 80, 0),
            tick: 0,
            bounce: None,
            catalog,
            pins,
            mouse: None,
            mouse_down: false,
            drag: None,
            resize: None,
        }
    }

    pub fn menu_len(&self) -> usize {
        self.catalog.len() + 4
    }

    pub fn animate(&mut self) {
        self.tick = self.tick.wrapping_add(1);
        if let Some((_, n)) = &mut self.bounce {
            *n = n.saturating_sub(1);
            if *n == 0 {
                self.bounce = None;
            }
        }
        for win in &mut self.windows {
            if !win.minimized {
                win.content.tick();
            }
        }
    }

    pub fn menu_rect(&self) -> Rect {
        let w = 28;
        let h = (self.menu_len() as u16) + 3;
        Rect::new(self.panel.x, self.panel.y.saturating_sub(h), w, h)
    }

    pub fn runner_rect(&self) -> Rect {
        let w = self.desktop.width.min(64).max(24);
        let x = self.desktop.x + (self.desktop.width.saturating_sub(w)) / 2;
        Rect::new(x, self.desktop.y.saturating_add(1), w, 3)
    }

    pub fn cursor_position(&self) -> Option<(u16, u16)> {
        if self.runner_open {
            let r = self.runner_rect();
            return Some((
                r.x.saturating_add(2)
                    .saturating_add(self.runner.cursor.min(60) as u16),
                r.y.saturating_add(1),
            ));
        }
        let id = self.focused?;
        let win = self.windows.iter().find(|w| w.id == id && !w.minimized)?;
        win.content.cursor(Window::body(win.rect(self.desktop)))
    }

    pub fn launch(&mut self, app_id: &str, command: Option<String>) {
        let spec = if let Some(cmd) = command {
            let Some(base) = self.catalog.iter().find(|s| s.id == "terminal").cloned() else {
                return;
            };
            let is_ps = base
                .exe
                .file_stem()
                .and_then(|s| s.to_str())
                .map(|s| s.eq_ignore_ascii_case("powershell") || s.eq_ignore_ascii_case("pwsh"))
                .unwrap_or(false);
            let args = if is_ps {
                vec!["-NoLogo".into(), "-NoExit".into(), "-Command".into(), cmd]
            } else {
                vec!["/K".into(), cmd]
            };
            Spec {
                id: "terminal",
                title: "Run",
                glyph: base.glyph,
                exe: base.exe,
                args,
            }
        } else {
            let Some(s) = self.catalog.iter().find(|s| s.id == app_id).cloned() else {
                return;
            };
            s
        };
        let id = self.next_id;
        self.next_id += 1;
        let w = 72u16.min(self.desktop.width.max(24));
        let h = 20u16.min(self.desktop.height.max(8));
        let cols = w.saturating_sub(2).max(8);
        let rows = h.saturating_sub(3).max(4);
        let x = 6 + (self.cascade * 4) % 28;
        let y = 1 + (self.cascade * 2) % 10;
        self.cascade += 1;
        let win = Window {
            id,
            title: spec.title.to_string(),
            app_id: spec.id.to_string(),
            icon: spec.glyph.to_string(),
            x,
            y,
            w,
            h,
            minimized: false,
            maximized: false,
            restore: None,
            content: PtySession::spawn(&spec, cols, rows),
        };
        self.windows.push(win);
        self.focused = Some(id);
        self.menu_open = false;
        self.runner_open = false;
        self.bounce = Some((spec.id.to_string(), 12));
    }

    pub fn close_id(&mut self, id: u32) {
        self.windows.retain(|w| w.id != id);
        if self.focused == Some(id) {
            self.focused = self.windows.iter().rev().find(|w| !w.minimized).map(|w| w.id);
        }
    }

    pub fn focus_id(&mut self, id: u32) {
        if let Some(pos) = self.windows.iter().position(|w| w.id == id) {
            let mut win = self.windows.remove(pos);
            win.minimized = false;
            self.windows.push(win);
            self.focused = Some(id);
        }
    }

    pub fn cycle_windows(&mut self) {
        if self.windows.is_empty() {
            return;
        }
        let visible: Vec<u32> = self.windows.iter().map(|w| w.id).collect();
        let next = match self.focused.and_then(|id| visible.iter().position(|x| *x == id)) {
            Some(i) => visible[(i + 1) % visible.len()],
            None => visible[0],
        };
        self.focus_id(next);
    }

    pub fn on_key(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);

        if ctrl && matches!(key.code, KeyCode::Char('q') | KeyCode::Char('Q')) {
            self.running = false;
            return;
        }
        if key.code == KeyCode::F(10) || (ctrl && matches!(key.code, KeyCode::Char(' '))) {
            self.menu_open = !self.menu_open;
            self.runner_open = false;
            return;
        }
        if key.code == KeyCode::F(2)
            || (ctrl && matches!(key.code, KeyCode::Char('r') | KeyCode::Char('R')))
            || (alt && key.code == KeyCode::F(2))
        {
            self.runner_open = !self.runner_open;
            self.menu_open = false;
            if self.runner_open {
                self.runner = Field::default();
            }
            return;
        }
        if key.code == KeyCode::F(3) || (alt && key.code == KeyCode::Tab) || (ctrl && key.code == KeyCode::Tab)
        {
            self.cycle_windows();
            return;
        }
        if key.code == KeyCode::F(1) {
            self.menu_open = !self.menu_open;
            return;
        }
        if ctrl && matches!(key.code, KeyCode::Char('w') | KeyCode::Char('W')) {
            if let Some(id) = self.focused {
                self.close_id(id);
            }
            return;
        }

        if self.menu_open {
            self.menu_key(key);
            return;
        }
        if self.runner_open {
            self.runner_key(key);
            return;
        }

        if let Some(id) = self.focused {
            if let Some(win) = self.windows.iter_mut().find(|w| w.id == id && !w.minimized) {
                win.content.handle_key(key);
            }
        }
    }

    fn menu_key(&mut self, key: KeyEvent) {
        let n = self.menu_len();
        match key.code {
            KeyCode::Esc => self.menu_open = false,
            KeyCode::Up | KeyCode::Char('k') => {
                self.menu_sel = if self.menu_sel == 0 { n - 1 } else { self.menu_sel - 1 };
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.menu_sel = (self.menu_sel + 1) % n;
            }
            KeyCode::Enter => self.activate_menu(),
            _ => {}
        }
    }

    fn activate_menu(&mut self) {
        let n = self.catalog.len();
        if self.menu_sel < n {
            let id = self.catalog[self.menu_sel].id;
            self.launch(id, None);
            return;
        }
        match self.menu_sel - n {
            0 => {
                self.theme = if self.theme.light {
                    Theme::win95_night()
                } else {
                    Theme::win95()
                };
            }
            1 => self.show_icons = !self.show_icons,
            2 => self.wall = self.wall.toggle(),
            _ => self.running = false,
        }
        self.menu_open = false;
    }

    fn runner_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => self.runner_open = false,
            KeyCode::Enter => {
                let q = self.runner.value.trim().to_string();
                self.runner_open = false;
                if q.is_empty() {
                    return;
                }
                let lower = q.to_lowercase();
                if let Some(s) = self
                    .catalog
                    .iter()
                    .find(|s| s.id == lower || s.title.to_lowercase() == lower)
                {
                    let id = s.id;
                    self.launch(id, None);
                } else {
                    self.launch("terminal", Some(q));
                }
            }
            _ => {
                self.runner.on_key(key);
            }
        }
    }

    pub fn on_mouse(&mut self, m: MouseEvent) {
        let x = m.column;
        let y = m.row;
        self.mouse = Some((x, y));
        match m.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                self.mouse_down = true;
                self.mouse_down(x, y);
            }
            MouseEventKind::Drag(MouseButton::Left) => self.mouse_drag(x, y),
            MouseEventKind::Up(MouseButton::Left) => {
                self.mouse_down = false;
                self.drag = None;
                self.resize = None;
            }
            MouseEventKind::Moved => {}
            _ => {}
        }
    }

    fn mouse_down(&mut self, x: u16, y: u16) {
        let hit = self.hit(x, y);
        if self.menu_open && !matches!(hit, Hit::MenuRow(_) | Hit::Launcher) && !contains(x, y, self.menu_rect())
        {
            self.menu_open = false;
        }
        if self.runner_open && !matches!(hit, Hit::Runner) && !contains(x, y, self.runner_rect()) {
            self.runner_open = false;
        }
        match hit {
            Hit::Launcher => {
                self.menu_open = !self.menu_open;
                self.runner_open = false;
            }
            Hit::Quick(id) | Hit::Icon(id) => self.launch(id, None),
            Hit::Task(id) => {
                let minimized = self
                    .windows
                    .iter()
                    .find(|w| w.id == id)
                    .map(|w| w.minimized)
                    .unwrap_or(false);
                if self.focused == Some(id) && !minimized {
                    if let Some(w) = self.windows.iter_mut().find(|w| w.id == id) {
                        w.minimized = true;
                    }
                    self.focused = self.windows.iter().rev().find(|w| !w.minimized).map(|w| w.id);
                } else {
                    self.focus_id(id);
                }
            }
            Hit::Clock => {}
            Hit::MenuRow(i) => {
                self.menu_sel = i;
                self.activate_menu();
            }
            Hit::WinClose(id) => self.close_id(id),
            Hit::WinMin(id) => {
                if let Some(w) = self.windows.iter_mut().find(|w| w.id == id) {
                    w.minimized = true;
                }
                if self.focused == Some(id) {
                    self.focused = self.windows.iter().rev().find(|w| !w.minimized).map(|w| w.id);
                }
            }
            Hit::WinMax(id) => {
                let desktop = self.desktop;
                if let Some(w) = self.windows.iter_mut().find(|w| w.id == id) {
                    w.toggle_max(desktop);
                }
                self.focus_id(id);
            }
            Hit::WinTitle(id) => {
                self.focus_id(id);
                if let Some(w) = self.windows.iter().find(|w| w.id == id) {
                    if !w.maximized {
                        self.drag = Some(Drag {
                            id,
                            grab_x: x as i32 - w.x as i32,
                            grab_y: y as i32 - w.y as i32,
                        });
                    }
                }
            }
            Hit::WinResize(id) => {
                self.focus_id(id);
                if let Some(w) = self.windows.iter().find(|w| w.id == id) {
                    if !w.maximized {
                        self.resize = Some(Resize {
                            id,
                            orig_w: w.w,
                            orig_h: w.h,
                            start_x: x,
                            start_y: y,
                        });
                    }
                }
            }
            Hit::WinBody(id) => {
                self.focus_id(id);
            }
            Hit::Runner | Hit::Desktop => {
                if matches!(hit, Hit::Desktop) {
                    self.menu_open = false;
                    self.runner_open = false;
                }
            }
        }
    }

    fn mouse_drag(&mut self, x: u16, y: u16) {
        if let Some(drag) = &self.drag {
            let id = drag.id;
            let gx = drag.grab_x;
            let gy = drag.grab_y;
            let desk = self.desktop;
            if let Some(w) = self.windows.iter_mut().find(|w| w.id == id) {
                let nx = (x as i32 - gx).clamp(-(w.w as i32) + 8, desk.width as i32 - 4);
                let ny = (y as i32 - gy).clamp(0, desk.height as i32 - 2);
                w.x = desk.x.saturating_add(nx.max(0) as u16);
                w.y = desk.y.saturating_add(ny as u16);
            }
        }
        if let Some(rs) = &self.resize {
            let id = rs.id;
            let ow = rs.orig_w;
            let oh = rs.orig_h;
            let sx = rs.start_x;
            let sy = rs.start_y;
            let desk = self.desktop;
            if let Some(w) = self.windows.iter_mut().find(|w| w.id == id) {
                let nw = (ow as i32 + x as i32 - sx as i32).clamp(28, desk.width as i32);
                let nh = (oh as i32 + y as i32 - sy as i32).clamp(8, desk.height as i32);
                w.w = nw as u16;
                w.h = nh as u16;
            }
        }
    }

    fn hit(&self, x: u16, y: u16) -> Hit {
        if self.runner_open && contains(x, y, self.runner_rect()) {
            return Hit::Runner;
        }
        if self.menu_open {
            if let Some(h) = self.menu_hit(x, y) {
                return h;
            }
        }
        if contains(x, y, self.panel) {
            return self.panel_hit(x, y);
        }
        for win in self.windows.iter().rev() {
            if win.minimized {
                continue;
            }
            let r = win.rect(self.desktop);
            if contains(x, y, r) {
                return chrome_hit(win.id, r, x, y);
            }
        }
        if self.show_icons {
            for (i, (id, _, _)) in self.pins.iter().enumerate() {
                if contains(x, y, icon_rect(self.desktop, i)) {
                    return Hit::Icon(id);
                }
            }
        }
        Hit::Desktop
    }

    fn menu_hit(&self, x: u16, y: u16) -> Option<Hit> {
        let r = self.menu_rect();
        if !contains(x, y, r) {
            return None;
        }
        let inner_y = y.saturating_sub(r.y.saturating_add(1));
        let i = inner_y as usize;
        let n = self.catalog.len();
        if i < n {
            return Some(Hit::MenuRow(i));
        }
        if i == n {
            return Some(Hit::Desktop);
        }
        if i < n + 5 {
            return Some(Hit::MenuRow(i - 1));
        }
        Some(Hit::Desktop)
    }

    fn panel_hit(&self, x: u16, y: u16) -> Hit {
        let bounce = self.bounce.as_ref().map(|(id, _)| id.as_str());
        let buttons = dock_buttons(
            self.panel,
            &self.windows,
            bounce,
            self.focused,
            &self.theme,
            "00:00",
            &self.pins,
        );
        for btn in buttons {
            if contains(x, y, btn.rect) {
                return btn.hit;
            }
        }
        Hit::Desktop
    }
}
