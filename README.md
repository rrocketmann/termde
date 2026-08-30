# TermDE

A small Windows 95-style desktop in the terminal. The shell is just a
window manager — **apps are real programs** (cmd, Python, vim, nethack, …)
running in a PTY inside each window.

![TermDE screenshot](screenshot.png)

## Run

Use **Windows Terminal** (colors need ANSI / VT mode):

```bat
cd termde
cargo run --release
```

If the desktop is gray with no teal/navy, the host console has VT off.
Windows Terminal and recent Windows 10+ cmd enable it; old `conhost` may not.

## Apps

Start menu lists whatever is on your PATH:

| App | Program |
|---|---|
| PowerShell | `powershell` |
| Command | `cmd.exe` |
| Files | `cmd /K dir` |
| Python | `python` |
| Links | [Links](http://links.twibright.com/) text web browser |
| Editor | `nvim` / `vim` / `nano` / `micro` / `edit` |

## Keys

`ctrl+space` menu · `ctrl+r` run a command · `ctrl+w` close window · `ctrl+q` quit
