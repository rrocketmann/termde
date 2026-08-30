mod app;
mod apps;
mod input;
mod pty;
mod theme;
mod ui;
mod wm;

use std::io::{self, stdout};
use std::panic;
use std::time::Duration;

use crossterm::cursor::{Hide, Show};
use crossterm::event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen, SetTitle,
};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;

use crate::app::App;

fn main() {
    enable_windows_vt();
    install_panic_hook();
    if let Err(e) = run_app() {
        let msg = format!("TermDE failed to start:\n{e}\n");
        let _ = std::fs::write("termde.log", &msg);
        eprintln!("{msg}");
        eprintln!("Press Enter to close...");
        let _ = io::stdin().read_line(&mut String::new());
        std::process::exit(1);
    }
}

fn run_app() -> Result<(), Box<dyn std::error::Error>> {
    let mut terminal = setup()?;
    let result = run(&mut terminal);
    restore()?;
    result
}

fn run(terminal: &mut Terminal<CrosstermBackend<io::Stdout>>) -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new();
    while app.running {
        app.animate();
        terminal.draw(|f| ui::draw(f, &mut app))?;
        if event::poll(Duration::from_millis(40))? {
            match event::read()? {
                Event::Key(key)
                    if key.kind == KeyEventKind::Press || key.kind == KeyEventKind::Repeat =>
                {
                    app.on_key(key)
                }
                Event::Mouse(m) => app.on_mouse(m),
                Event::Resize(_, _) => {}
                _ => {}
            }
        }
    }
    Ok(())
}

fn setup() -> Result<Terminal<CrosstermBackend<io::Stdout>>, Box<dyn std::error::Error>> {
    enable_windows_vt();
    enable_raw_mode()?;
    let mut out = stdout();
    execute!(
        out,
        SetTitle("TermDE"),
        EnterAlternateScreen,
        EnableMouseCapture,
        Hide
    )?;
    Ok(Terminal::new(CrosstermBackend::new(out))?)
}

fn restore() -> io::Result<()> {
    disable_raw_mode()?;
    execute!(stdout(), Show, LeaveAlternateScreen, DisableMouseCapture)?;
    Ok(())
}

fn install_panic_hook() {
    let orig = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        let _ = restore();
        orig(info);
    }));
}

/// Windows will not print ANSI colors until VT processing is on.
fn enable_windows_vt() {
    #[cfg(windows)]
    unsafe {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetStdHandle(n: i32) -> *mut core::ffi::c_void;
            fn GetConsoleMode(h: *mut core::ffi::c_void, m: *mut u32) -> i32;
            fn SetConsoleMode(h: *mut core::ffi::c_void, m: u32) -> i32;
        }
        const STD_OUTPUT_HANDLE: i32 = -11;
        const STD_ERROR_HANDLE: i32 = -12;
        const ENABLE_PROCESSED_OUTPUT: u32 = 0x0001;
        const ENABLE_VIRTUAL_TERMINAL_PROCESSING: u32 = 0x0004;
        const ENABLE_WRAP: u32 = 0x0002;
        for handle in [STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
            let h = GetStdHandle(handle);
            if h.is_null() || h == (-1isize as *mut core::ffi::c_void) {
                continue;
            }
            let mut mode = 0u32;
            if GetConsoleMode(h, &mut mode) == 0 {
                continue;
            }
            mode |= ENABLE_PROCESSED_OUTPUT | ENABLE_VIRTUAL_TERMINAL_PROCESSING | ENABLE_WRAP;
            let _ = SetConsoleMode(h, mode);
        }
    }
}
