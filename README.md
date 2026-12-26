# Legend Type

IDLE-like GUI text editor in Rust (egui/eframe, same as Legend terminal). Zero AI.
Everything configurable in-UI: themes, every colour, font, font size, tab width,
line numbers, word wrap, keybindings, per-language run commands. Settings persist
to `~/.config/legend-type/config.txt`.

## Features
- Tabs, open/save/save-as with built-in file chooser, recent files
- Syntax highlighting + run support: Python, JavaScript, TypeScript, HTML, CSS,
  Rust, C, C++, Shell, JSON, Markdown, Java, Go, Ruby, PHP, Lua, SQL, YAML, TOML, XML
- F5 / Ctrl+R run with output pane, Shift+F5 stop
- Find/replace, go to line, toggle comment, duplicate line
- 6 themes (Legend Dark default) + per-colour customisation
- Style in Settings -> Editor: Modern layered (default) or Liquid glass
  (translucent frosted panels, glossy edges)
- All keybindings rebindable in Settings (Ctrl+S save, Ctrl+X cut, Ctrl+Q quit,
  Ctrl+O open, Ctrl+R run, Ctrl+U update, ...)

## Update
Ctrl+U checks GitHub (mathurMaster47/LegendType) VERSION, downloads source,
rebuilds with cargo, replaces the binary. Bump VERSION + VERSION constant in
src/main.rs every release.

## Build
cargo build --release   # binary: target/release/legend-type

Modern layered look: panels/editor float as rounded cards with gaps and
subtle borders over a darker base - depth from colour layers only, no
shadows, no glass. Applies to every theme.
