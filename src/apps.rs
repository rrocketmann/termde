use std::env;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Spec {
    pub id: &'static str,
    pub title: &'static str,
    pub glyph: &'static str,
    pub exe: PathBuf,
    pub args: Vec<String>,
}

pub fn discover() -> Vec<Spec> {
    let mut out = Vec::new();
    let cmd = comspec();
    let home = env::var("USERPROFILE")
        .or_else(|_| env::var("HOME"))
        .unwrap_or_else(|_| ".".into());

    if let Some(ps) = find("powershell") {
        out.push(Spec {
            id: "terminal",
            title: "PowerShell",
            glyph: "PS",
            exe: ps,
            args: vec!["-NoLogo".into(), "-NoExit".into()],
        });
        out.push(Spec {
            id: "cmd",
            title: "Command",
            glyph: ">_",
            exe: cmd.clone(),
            args: vec![],
        });
    } else {
        out.push(Spec {
            id: "terminal",
            title: "Command",
            glyph: ">_",
            exe: cmd.clone(),
            args: vec![],
        });
    }
    out.push(Spec {
        id: "files",
        title: "Files",
        glyph: "DIR",
        exe: cmd.clone(),
        args: vec![
            "/K".into(),
            format!("cd /d \"{home}\" && dir /w"),
        ],
    });

    if let Some(exe) = find("python").or_else(|| find("python3")).or_else(|| find("py")) {
        out.push(Spec {
            id: "python",
            title: "Python",
            glyph: "PY",
            exe,
            args: vec![],
        });
    }
    if let Some(exe) = first_found(&["nvim", "vim", "nano", "micro", "edit"]) {
        out.push(Spec {
            id: "editor",
            title: "Editor",
            glyph: "EDT",
            exe,
            args: vec![],
        });
    }
    if let Some(exe) = first_found(&["links", "lynx", "w3m", "elinks"]) {
        out.push(Spec {
            id: "web",
            title: "Links",
            glyph: "WWW",
            exe,
            args: vec!["https://lite.duckduckgo.com/lite/".into()],
        });
    }
    out
}

pub fn pins(catalog: &[Spec]) -> Vec<(&'static str, &'static str, &'static str)> {
    let prefer = [
        "terminal",
        "files",
        "web",
        "python",
        "cmd",
        "editor",
    ];
    let mut out = Vec::new();
    for id in prefer {
        if let Some(s) = catalog.iter().find(|s| s.id == id) {
            if !out.iter().any(|(x, _, _)| *x == id) && out.len() < 4 {
                out.push((s.id, s.glyph, s.title));
            }
        }
    }
    out
}

pub fn glyph(id: &str) -> &'static str {
    match id {
        "terminal" => "PS",
        "cmd" => ">_",
        "files" => "DIR",
        "powershell" => "PS",
        "python" => "PY",
        "editor" => "EDT",
        "web" => "WWW",
        _ => "APP",
    }
}

fn comspec() -> PathBuf {
    env::var_os("ComSpec")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows\System32\cmd.exe"))
}

fn first_found(names: &[&str]) -> Option<PathBuf> {
    names.iter().find_map(|n| find(n))
}

fn find(name: &str) -> Option<PathBuf> {
    let p = Path::new(name);
    if p.is_file() {
        return Some(p.to_path_buf());
    }
    let exts = ["", ".exe", ".cmd", ".bat", ".com"];
    let mut dirs: Vec<PathBuf> = env::var_os("PATH")
        .map(|p| env::split_paths(&p).collect())
        .unwrap_or_default();
    for extra in [
        r"C:\Program Files\links",
        r"C:\Program Files (x86)\links",
        r"C:\Program Files\Links",
        r"C:\Program Files (x86)\Links",
    ] {
        dirs.push(PathBuf::from(extra));
    }
    for dir in dirs {
        for ext in exts {
            let cand = dir.join(format!("{name}{ext}"));
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}
