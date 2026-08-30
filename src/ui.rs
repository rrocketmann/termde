use chrono::Local;
use ratatui::layout::{Alignment, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, Paragraph};
use ratatui::Frame;

use crate::app::App;
use crate::apps::glyph;
use crate::input::clip;
use crate::theme::Theme;
use crate::wm::{desktop_rect, dock_band, dock_buttons, icon_rect, DockBtn, Window};

pub fn draw(f: &mut Frame, app: &mut App) {
    let area = f.area();
    app.term = area;
    app.menubar = Rect::new(area.x, area.y, area.width, 0);
    app.desktop = desktop_rect(area);
    app.panel = dock_band(area);

    draw_wallpaper(f, app);
    if app.show_icons {
        draw_icons(f, app);
    }
    draw_windows(f, app);
    draw_taskbar(f, app);
    if app.menu_open {
        draw_menu(f, app);
    }
    if app.runner_open {
        draw_runner(f, app);
    }
    draw_mouse(f, app);
}

fn draw_wallpaper(f: &mut Frame, app: &App) {
    let theme = app.theme;
    let bg = app.wall.color();
    f.render_widget(
        Block::new().style(Style::default().bg(bg).fg(theme.highlight)),
        app.desktop,
    );
    f.render_widget(Block::new().style(Style::default().bg(theme.dock)), app.panel);
}

fn draw_icons(f: &mut Frame, app: &App) {
    let theme = app.theme;
    let desk = app.wall.color();
    for (i, (id, g, label)) in app.pins.iter().enumerate() {
        let r = icon_rect(app.desktop, i);
        if r.y + r.height > app.desktop.y + app.desktop.height {
            break;
        }
        let color = theme.tint(id);
        let art = format!("+---+\n|{g}|\n+---+");
        f.render_widget(
            Paragraph::new(art).style(
                Style::default()
                    .fg(color)
                    .bg(desk)
                    .add_modifier(Modifier::BOLD),
            ),
            Rect::new(r.x, r.y, r.width, 3),
        );
        f.render_widget(
            Paragraph::new(*label).alignment(Alignment::Center).style(
                Style::default()
                    .fg(theme.highlight)
                    .bg(desk)
                    .add_modifier(Modifier::BOLD),
            ),
            Rect::new(r.x, r.y + 3, r.width, 1),
        );
    }
}

fn draw_windows(f: &mut Frame, app: &mut App) {
    let theme = app.theme;
    let desktop = app.desktop;
    let focused = app.focused;
    for win in &mut app.windows {
        if win.minimized {
            continue;
        }
        let r = win.rect(desktop).intersection(desktop);
        if r.width < 8 || r.height < 5 {
            continue;
        }
        f.render_widget(Clear, r);
        let active = focused == Some(win.id);
        draw_window(f, win, r, active, &theme);
    }
}

fn draw_window(f: &mut Frame, win: &mut Window, r: Rect, active: bool, theme: &Theme) {
    let block = Block::bordered()
        .border_type(BorderType::Plain)
        .border_style(Style::default().fg(theme.text).bg(theme.window))
        .style(Style::default().bg(theme.window).fg(theme.text));
    let inner = block.inner(r);
    f.render_widget(block, r);

    let title_bg = if active { theme.title_bg } else { theme.inactive };
    let title_fg = theme.title_fg;
    let title_r = Rect::new(inner.x, inner.y, inner.width, 1);
    f.render_widget(Block::new().style(Style::default().bg(title_bg)), title_r);

    let g = glyph(&win.app_id);
    let title = clip(&win.title, title_r.width.saturating_sub(16) as usize);
    let max_ch = if win.maximized { "=" } else { "o" };
    let line = Line::from(vec![
        Span::styled(
            format!(" [{g}] {title}"),
            Style::default()
                .fg(title_fg)
                .bg(title_bg)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            " ".repeat(title_r.width.saturating_sub(16 + title.len() as u16) as usize),
            Style::default().bg(title_bg),
        ),
        Span::styled(
            "[-]",
            Style::default()
                .fg(theme.text)
                .bg(theme.minimize)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("[{max_ch}]"),
            Style::default()
                .fg(theme.text)
                .bg(theme.maximize)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            "[x]",
            Style::default()
                .fg(theme.highlight)
                .bg(theme.close)
                .add_modifier(Modifier::BOLD),
        ),
    ]);
    f.render_widget(Paragraph::new(line), title_r);

    let body = Window::body(r);
    if body.height > 0 {
        win.content.render(f, body);
    }
}

fn draw_taskbar(f: &mut Frame, app: &App) {
    let theme = app.theme;
    let panel = app.panel;
    f.render_widget(
        Block::bordered()
            .border_type(BorderType::Plain)
            .border_style(Style::default().fg(theme.highlight).bg(theme.dock))
            .style(Style::default().bg(theme.dock).fg(theme.text)),
        panel,
    );

    let blink = (app.tick / 8) % 2 == 0;
    let now = Local::now();
    let clock = if blink {
        now.format("%H:%M").to_string()
    } else {
        now.format("%H %M").to_string()
    };
    let bounce = app.bounce.as_ref().map(|(id, _)| id.as_str());
    let buttons = dock_buttons(
        panel,
        &app.windows,
        bounce,
        app.focused,
        &theme,
        &clock,
        &app.pins,
    );
    for btn in &buttons {
        draw_task_btn(f, btn, app.menu_open, &theme);
    }
}

fn draw_task_btn(f: &mut Frame, btn: &DockBtn, menu_open: bool, theme: &Theme) {
    let start = matches!(btn.hit, crate::wm::Hit::Launcher);
    let filled = btn.filled || (start && menu_open);
    let (fg, bg, border) = if filled {
        (theme.highlight, theme.accent, theme.text)
    } else {
        (btn.color, theme.dock, theme.text)
    };
    let block = Block::bordered()
        .border_type(BorderType::Plain)
        .border_style(Style::default().fg(border).bg(bg))
        .style(Style::default().bg(bg));
    let inner = block.inner(btn.rect);
    f.render_widget(block, btn.rect);
    f.render_widget(
        Paragraph::new(btn.label.as_str())
            .alignment(Alignment::Center)
            .style(Style::default().fg(fg).bg(bg).add_modifier(Modifier::BOLD)),
        inner,
    );
}

fn draw_menu(f: &mut Frame, app: &App) {
    let theme = app.theme;
    let r = app.menu_rect();
    f.render_widget(Clear, r);
    let mut lines: Vec<Line> = Vec::new();
    for (i, spec) in app.catalog.iter().enumerate() {
        lines.push(menu_row(
            i == app.menu_sel,
            spec.glyph,
            spec.title,
            theme.tint(spec.id),
            &theme,
        ));
    }
    lines.push(Line::from(Span::styled(
        " ---------------",
        Style::default().fg(theme.secondary).bg(theme.dock),
    )));
    let extra = [
        ("SET", "Theme", theme.yellow),
        ("ICO", "Icons", theme.green),
        ("WLL", "Wallpaper", theme.yellow),
        ("X", "Leave", theme.danger),
    ];
    let base = app.catalog.len();
    for (j, (g, name, tint)) in extra.iter().enumerate() {
        let idx = base + j;
        // skip the separator in selection mapping: menu_sel indexes catalog then extras
        lines.push(menu_row(idx == app.menu_sel, g, name, *tint, &theme));
    }
    f.render_widget(
        Paragraph::new(lines).block(
            Block::bordered()
                .border_type(BorderType::Double)
                .title(" Programs ")
                .border_style(Style::default().fg(theme.text).bg(theme.dock))
                .style(Style::default().bg(theme.dock).fg(theme.text)),
        ),
        r,
    );
}

fn menu_row<'a>(sel: bool, g: &'a str, name: &'a str, tint: ratatui::style::Color, theme: &Theme) -> Line<'a> {
    let (fg, bg) = if sel {
        (theme.highlight, theme.accent)
    } else {
        (theme.text, theme.dock)
    };
    Line::from(vec![
        Span::styled(" ", Style::default().bg(bg)),
        Span::styled(
            format!("[{g}]"),
            Style::default()
                .fg(if sel { theme.yellow } else { tint })
                .bg(bg)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(format!(" {name} "), Style::default().fg(fg).bg(bg)),
    ])
}

fn draw_mouse(f: &mut Frame, app: &App) {
    let area = f.area();
    if let Some((x, y)) = app.cursor_position() {
        if x < area.width && y < area.height {
            f.render_widget(
                Paragraph::new("_").style(
                    Style::default()
                        .fg(app.theme.highlight)
                        .bg(app.theme.accent)
                        .add_modifier(Modifier::BOLD),
                ),
                Rect::new(x, y, 1, 1),
            );
        }
    }
    let Some((x, y)) = app.mouse else {
        return;
    };
    if x >= area.width || y >= area.height {
        return;
    }
    let ch = if app.mouse_down { "X" } else { "+" };
    f.render_widget(
        Paragraph::new(ch).style(
            Style::default()
                .fg(app.theme.highlight)
                .bg(app.theme.danger)
                .add_modifier(Modifier::BOLD),
        ),
        Rect::new(x, y, 1, 1),
    );
}

fn draw_runner(f: &mut Frame, app: &App) {
    let theme = app.theme;
    let r = app.runner_rect();
    f.render_widget(Clear, r);
    f.render_widget(
        Paragraph::new(format!(" {}", app.runner.value)).block(
            Block::bordered()
                .border_type(BorderType::Double)
                .title(" Run ")
                .border_style(Style::default().fg(theme.text).bg(theme.window))
                .style(Style::default().bg(theme.window).fg(theme.text)),
        ),
        r,
    );
}
