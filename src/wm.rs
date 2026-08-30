use crate::apps::glyph;
use crate::pty::PtySession;
use crate::theme::Theme;
use ratatui::layout::Rect;
use ratatui::style::Color;

#[derive(Debug)]
pub struct Window {
    pub id: u32,
    pub title: String,
    pub app_id: String,
    pub icon: String,
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
    pub minimized: bool,
    pub maximized: bool,
    pub restore: Option<(u16, u16, u16, u16)>,
    pub content: PtySession,
}

impl Window {
    pub fn rect(&self, desktop: Rect) -> Rect {
        if self.maximized {
            desktop
        } else {
            Rect::new(self.x, self.y, self.w.max(24), self.h.max(8))
        }
    }

    pub fn inner(rect: Rect) -> Rect {
        Rect::new(
            rect.x.saturating_add(1),
            rect.y.saturating_add(1),
            rect.width.saturating_sub(2),
            rect.height.saturating_sub(2),
        )
    }

    pub fn body(rect: Rect) -> Rect {
        let inner = Self::inner(rect);
        Rect::new(
            inner.x,
            inner.y.saturating_add(1),
            inner.width,
            inner.height.saturating_sub(1),
        )
    }

    pub fn toggle_max(&mut self, desktop: Rect) {
        if self.maximized {
            if let Some((x, y, w, h)) = self.restore.take() {
                self.x = x;
                self.y = y;
                self.w = w;
                self.h = h;
            }
            self.maximized = false;
        } else {
            self.restore = Some((self.x, self.y, self.w, self.h));
            self.x = desktop.x;
            self.y = desktop.y;
            self.w = desktop.width;
            self.h = desktop.height;
            self.maximized = true;
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Hit {
    Desktop,
    Icon(&'static str),
    Launcher,
    Quick(&'static str),
    Task(u32),
    Clock,
    MenuRow(usize),
    Runner,
    WinTitle(u32),
    WinMin(u32),
    WinMax(u32),
    WinClose(u32),
    WinResize(u32),
    WinBody(u32),
}

pub fn icon_rect(desktop: Rect, i: usize) -> Rect {
    Rect::new(
        desktop.x.saturating_add(2),
        desktop.y.saturating_add(1 + (i as u16) * 6),
        12,
        5,
    )
}

pub fn chrome_hit(id: u32, r: Rect, x: u16, y: u16) -> Hit {
    let title_y = r.y.saturating_add(1);
    if y == r.y || y == title_y {
        let right = r.x.saturating_add(r.width);
        if x + 1 >= right.saturating_sub(3) && x < right.saturating_sub(1) {
            return Hit::WinClose(id);
        }
        if x + 1 >= right.saturating_sub(6) {
            return Hit::WinMax(id);
        }
        if x + 1 >= right.saturating_sub(9) {
            return Hit::WinMin(id);
        }
        return Hit::WinTitle(id);
    }
    if y + 1 >= r.y.saturating_add(r.height) && x + 2 >= r.x.saturating_add(r.width) {
        return Hit::WinResize(id);
    }
    Hit::WinBody(id)
}

pub const DOCK_H: u16 = 3;

pub fn dock_band(screen: Rect) -> Rect {
    let h = DOCK_H.min(screen.height);
    Rect::new(
        screen.x,
        screen.y.saturating_add(screen.height.saturating_sub(h)),
        screen.width,
        h,
    )
}

pub fn desktop_rect(screen: Rect) -> Rect {
    let bot = DOCK_H.min(screen.height);
    Rect::new(
        screen.x,
        screen.y,
        screen.width,
        screen.height.saturating_sub(bot),
    )
}

#[derive(Clone, Debug)]
pub struct DockBtn {
    pub rect: Rect,
    pub hit: Hit,
    pub label: String,
    pub color: Color,
    pub filled: bool,
}

fn cell_w(label: &str) -> u16 {
    (label.chars().count() as u16 + 2).clamp(5, 16)
}

pub fn dock_buttons(
    band: Rect,
    windows: &[Window],
    bounce: Option<&str>,
    focused: Option<u32>,
    theme: &Theme,
    clock: &str,
    pins: &[(&'static str, &'static str, &'static str)],
) -> Vec<DockBtn> {
    struct Spec {
        label: String,
        hit: Hit,
        color: Color,
        filled: bool,
    }
    let mut specs: Vec<Spec> = Vec::new();
    specs.push(Spec {
        label: "Start".into(),
        hit: Hit::Launcher,
        color: theme.green,
        filled: bounce == Some("launcher"),
    });
    for (id, g, _) in pins {
        specs.push(Spec {
            label: format!("[{g}]"),
            hit: Hit::Quick(id),
            color: theme.tint(id),
            filled: bounce == Some(id)
                || windows
                    .iter()
                    .any(|w| w.app_id == *id && !w.minimized && focused == Some(w.id)),
        });
    }
    for win in windows {
        let g = glyph(&win.app_id);
        let name: String = win.title.chars().take(8).collect();
        specs.push(Spec {
            label: format!("[{g} {name}]"),
            hit: Hit::Task(win.id),
            color: theme.tint(&win.app_id),
            filled: focused == Some(win.id) && !win.minimized,
        });
    }

    let clock_w = cell_w(clock).max(10);
    let mut x = band.x.saturating_add(1);
    let mut out = Vec::new();
    let limit = band
        .x
        .saturating_add(band.width)
        .saturating_sub(clock_w)
        .saturating_sub(2);
    for spec in specs {
        let w = cell_w(&spec.label);
        if x.saturating_add(w) > limit {
            break;
        }
        out.push(DockBtn {
            rect: Rect::new(x, band.y, w, band.height.max(3)),
            hit: spec.hit,
            label: spec.label,
            color: spec.color,
            filled: spec.filled,
        });
        x = x.saturating_add(w + 1);
    }
    let clock_x = band.x.saturating_add(band.width.saturating_sub(clock_w + 1));
    out.push(DockBtn {
        rect: Rect::new(clock_x, band.y, clock_w, band.height.max(3)),
        hit: Hit::Clock,
        label: clock.to_string(),
        color: theme.text,
        filled: false,
    });
    out
}
