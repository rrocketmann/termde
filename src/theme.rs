use ratatui::style::Color;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WallpaperStyle {
    Teal,
    Green,
}

impl WallpaperStyle {
    pub fn toggle(self) -> Self {
        match self {
            Self::Teal => Self::Green,
            Self::Green => Self::Teal,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Teal => "Teal",
            Self::Green => "Green",
        }
    }

    pub fn color(self) -> Color {
        match self {
            Self::Teal => Color::Indexed(6),
            Self::Green => Color::Indexed(2),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub desktop: Color,
    pub dock: Color,
    pub window: Color,
    pub accent: Color,
    pub text: Color,
    pub secondary: Color,
    pub title_fg: Color,
    pub title_bg: Color,
    pub inactive: Color,
    pub danger: Color,
    pub highlight: Color,
    pub yellow: Color,
    pub green: Color,
    pub close: Color,
    pub minimize: Color,
    pub maximize: Color,
    pub light: bool,
}

impl Theme {
    pub fn win95() -> Self {
        Self {
            desktop: Color::Indexed(6),
            dock: Color::Indexed(7),
            window: Color::Indexed(7),
            accent: Color::Indexed(4),
            text: Color::Indexed(0),
            secondary: Color::Indexed(8),
            title_fg: Color::Indexed(15),
            title_bg: Color::Indexed(4),
            inactive: Color::Indexed(8),
            danger: Color::Indexed(9),
            highlight: Color::Indexed(15),
            yellow: Color::Indexed(11),
            green: Color::Indexed(10),
            close: Color::Indexed(9),
            minimize: Color::Indexed(11),
            maximize: Color::Indexed(10),
            light: true,
        }
    }

    pub fn win95_night() -> Self {
        Self {
            desktop: Color::Indexed(0),
            dock: Color::Indexed(8),
            window: Color::Indexed(8),
            accent: Color::Indexed(12),
            text: Color::Indexed(15),
            secondary: Color::Indexed(7),
            title_fg: Color::Indexed(15),
            title_bg: Color::Indexed(4),
            inactive: Color::Indexed(0),
            danger: Color::Indexed(9),
            highlight: Color::Indexed(15),
            yellow: Color::Indexed(11),
            green: Color::Indexed(10),
            close: Color::Indexed(9),
            minimize: Color::Indexed(11),
            maximize: Color::Indexed(10),
            light: false,
        }
    }

    pub fn tint(self, id: &str) -> Color {
        match id {
            "terminal" | "powershell" => Color::Indexed(12),
            "cmd" => self.green,
            "files" => self.yellow,
            "python" => Color::Indexed(11),
            "editor" => Color::Indexed(13),
            "web" => Color::Indexed(14),
            _ => self.accent,
        }
    }
}
