use std::io::{Read, Write};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use portable_pty::{native_pty_system, CommandBuilder, MasterPty, PtySize};
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

use crate::apps::Spec;

pub struct PtySession {
    inner: Inner,
}

impl std::fmt::Debug for PtySession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PtySession")
    }
}

enum Inner {
    Live {
        parser: vt100::Parser,
        writer: Arc<Mutex<Box<dyn Write + Send>>>,
        rx: Receiver<Vec<u8>>,
        child: Box<dyn portable_pty::Child + Send + Sync>,
        master: Box<dyn MasterPty + Send>,
        rows: u16,
        cols: u16,
        dead: bool,
    },
    Failed(String),
}

impl PtySession {
    pub fn spawn(spec: &Spec, cols: u16, rows: u16) -> Self {
        match spawn_inner(spec, cols.max(8), rows.max(4)) {
            Ok(inner) => Self { inner },
            Err(e) => Self {
                inner: Inner::Failed(e),
            },
        }
    }

    pub fn tick(&mut self) {
        self.pump();
    }

    fn pump(&mut self) {
        let Inner::Live {
            parser,
            rx,
            child,
            dead,
            ..
        } = &mut self.inner
        else {
            return;
        };
        loop {
            match rx.try_recv() {
                Ok(buf) => parser.process(&buf),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    *dead = true;
                    break;
                }
            }
        }
        if let Ok(Some(_)) = child.try_wait() {
            *dead = true;
        }
    }

    pub fn render(&mut self, f: &mut Frame, area: Rect) {
        match &mut self.inner {
            Inner::Failed(err) => {
                f.render_widget(
                    Paragraph::new(format!("could not start app\n\n{err}"))
                        .style(Style::default().fg(Color::Yellow).bg(Color::Black)),
                    area,
                );
            }
            Inner::Live {
                parser,
                master,
                rows,
                cols,
                dead,
                rx,
                child,
                ..
            } => {
                let nr = area.height.max(4);
                let nc = area.width.max(8);
                if nr != *rows || nc != *cols {
                    *rows = nr;
                    *cols = nc;
                    let _ = master.resize(PtySize {
                        rows: nr,
                        cols: nc,
                        pixel_width: 0,
                        pixel_height: 0,
                    });
                    *parser = vt100::Parser::new(nr, nc, 200);
                }
                loop {
                    match rx.try_recv() {
                        Ok(buf) => parser.process(&buf),
                        Err(TryRecvError::Empty) => break,
                        Err(TryRecvError::Disconnected) => {
                            *dead = true;
                            break;
                        }
                    }
                }
                if let Ok(Some(_)) = child.try_wait() {
                    *dead = true;
                }
                let screen = parser.screen();
                let mut lines: Vec<Line> = Vec::new();
                for row in 0..area.height {
                    let mut spans: Vec<Span> = Vec::new();
                    for col in 0..area.width {
                        let (text, style) = match screen.cell(row, col) {
                            Some(cell) => {
                                let mut t = cell.contents();
                                if t.is_empty() {
                                    t = " ".into();
                                }
                                (t, cell_style(cell))
                            }
                            None => (
                                " ".into(),
                                Style::default().bg(Color::Indexed(0)).fg(Color::Indexed(7)),
                            ),
                        };
                        spans.push(Span::styled(text, style));
                    }
                    lines.push(Line::from(spans));
                }
                let ended = *dead;
                f.render_widget(Paragraph::new(lines), area);
                if ended {
                    f.render_widget(
                        Paragraph::new(" [ended — ctrl+w closes] ").style(
                            Style::default()
                                .fg(Color::Black)
                                .bg(Color::Yellow)
                                .add_modifier(Modifier::BOLD),
                        ),
                        Rect::new(
                            area.x,
                            area.y.saturating_add(area.height.saturating_sub(1)),
                            area.width,
                            1,
                        ),
                    );
                }
            }
        }
    }

    pub fn cursor(&self, area: Rect) -> Option<(u16, u16)> {
        let Inner::Live { parser, dead, .. } = &self.inner else {
            return None;
        };
        if *dead {
            return None;
        }
        let (row, col) = parser.screen().cursor_position();
        Some((area.x.saturating_add(col), area.y.saturating_add(row)))
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        let Inner::Live { writer, dead, .. } = &mut self.inner else {
            return;
        };
        if *dead {
            return;
        }
        let bytes = key_bytes(key);
        if bytes.is_empty() {
            return;
        }
        if let Ok(mut w) = writer.lock() {
            let _ = w.write_all(&bytes);
            let _ = w.flush();
        }
    }
}

impl Drop for PtySession {
    fn drop(&mut self) {
        if let Inner::Live { child, .. } = &mut self.inner {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn key_bytes(key: KeyEvent) -> Vec<u8> {
    if key.modifiers.contains(KeyModifiers::CONTROL) {
        if let KeyCode::Char(c) = key.code {
            let b = c.to_ascii_lowercase() as u8 & 0x1f;
            if b != 0 {
                return vec![b];
            }
        }
    }
    match key.code {
        KeyCode::Char(c) => {
            let mut buf = [0u8; 4];
            c.encode_utf8(&mut buf).as_bytes().to_vec()
        }
        KeyCode::Enter => b"\r".to_vec(),
        KeyCode::Backspace => vec![0x7f],
        KeyCode::Delete => b"\x1b[3~".to_vec(),
        KeyCode::Tab => b"\t".to_vec(),
        KeyCode::Esc => b"\x1b".to_vec(),
        KeyCode::Up => b"\x1b[A".to_vec(),
        KeyCode::Down => b"\x1b[B".to_vec(),
        KeyCode::Right => b"\x1b[C".to_vec(),
        KeyCode::Left => b"\x1b[D".to_vec(),
        KeyCode::Home => b"\x1b[H".to_vec(),
        KeyCode::End => b"\x1b[F".to_vec(),
        KeyCode::PageUp => b"\x1b[5~".to_vec(),
        KeyCode::PageDown => b"\x1b[6~".to_vec(),
        KeyCode::Insert => b"\x1b[2~".to_vec(),
        _ => Vec::new(),
    }
}

fn spawn_inner(spec: &Spec, cols: u16, rows: u16) -> Result<Inner, String> {
    let sys = native_pty_system();
    let pair = sys
        .openpty(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        })
        .map_err(|e| e.to_string())?;

    let mut cmd = CommandBuilder::new(spec.exe.as_os_str());
    for a in &spec.args {
        cmd.arg(a);
    }
    if let Ok(home) = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")) {
        cmd.cwd(home);
    }
    cmd.env("TERM", "xterm-256color");
    cmd.env("COLORTERM", "truecolor");

    let child = pair.slave.spawn_command(cmd).map_err(|e| e.to_string())?;
    let mut reader = pair.master.try_clone_reader().map_err(|e| e.to_string())?;
    let writer = pair.master.take_writer().map_err(|e| e.to_string())?;
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut buf = [0u8; 4096];
        loop {
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    if tx.send(buf[..n].to_vec()).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });
    Ok(Inner::Live {
        parser: vt100::Parser::new(rows, cols, 200),
        writer: Arc::new(Mutex::new(writer)),
        rx,
        child,
        master: pair.master,
        rows,
        cols,
        dead: false,
    })
}

fn cell_style(cell: &vt100::Cell) -> Style {
    let mut st = Style::default()
        .fg(map_color(cell.fgcolor(), false))
        .bg(map_color(cell.bgcolor(), true));
    if cell.bold() {
        st = st.add_modifier(Modifier::BOLD);
    }
    if cell.underline() {
        st = st.add_modifier(Modifier::UNDERLINED);
    }
    if cell.inverse() {
        st = st.add_modifier(Modifier::REVERSED);
    }
    st
}

fn map_color(c: vt100::Color, is_bg: bool) -> Color {
    match c {
        vt100::Color::Default => {
            if is_bg {
                Color::Indexed(0)
            } else {
                Color::Indexed(7)
            }
        }
        vt100::Color::Idx(n) => Color::Indexed(n),
        vt100::Color::Rgb(r, g, b) => Color::Rgb(r, g, b),
    }
}
