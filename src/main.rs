// Legend Type - IDLE-like GUI editor in Rust/egui. Zero AI. Everything configurable in-UI.
use eframe::egui;
use egui::{Color32, FontId, Key, Modifiers, RichText, TextFormat};
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};

const VERSION: &str = "1.0.3";

// ---------- colours / themes ----------
#[derive(Clone, PartialEq)]
struct Palette {
    bg: Color32, fg: Color32, gutter_bg: Color32, gutter_fg: Color32,
    cursor: Color32, select_bg: Color32, keyword: Color32, string: Color32,
    comment: Color32, number: Color32, function: Color32, tag: Color32,
    attr: Color32, accent: Color32, panel_bg: Color32, panel_fg: Color32,
}
fn hex(s: &str) -> Color32 {
    let s = s.trim_start_matches('#');
    let v = u32::from_str_radix(s, 16).unwrap_or(0);
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}
fn to_hex(c: Color32) -> String { format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b()) }

fn theme_palette(name: &str) -> Palette {
    match name {
        "Midnight" => Palette { bg: hex("0a0f1e"), fg: hex("dbeafe"), gutter_bg: hex("0d1428"), gutter_fg: hex("4a5a7a"), cursor: hex("60a5fa"), select_bg: hex("1e3a5f"), keyword: hex("93c5fd"), string: hex("86efac"), comment: hex("64748b"), number: hex("fca5a5"), function: hex("67e8f9"), tag: hex("93c5fd"), attr: hex("a5f3fc"), accent: hex("60a5fa"), panel_bg: hex("0d1428"), panel_fg: hex("c9d4e8") },
        "Matrix" => Palette { bg: hex("000000"), fg: hex("00ff41"), gutter_bg: hex("001a05"), gutter_fg: hex("008f11"), cursor: hex("00ff41"), select_bg: hex("003b00"), keyword: hex("00ff41"), string: hex("7dff9a"), comment: hex("008f11"), number: hex("ccffcc"), function: hex("00e5ff"), tag: hex("00ff41"), attr: hex("7dff9a"), accent: hex("00ff41"), panel_bg: hex("001a05"), panel_fg: hex("00ff41") },
        "Dracula" => Palette { bg: hex("282a36"), fg: hex("f8f8f2"), gutter_bg: hex("21222c"), gutter_fg: hex("6272a4"), cursor: hex("f8f8f2"), select_bg: hex("44475a"), keyword: hex("ff79c6"), string: hex("f1fa8c"), comment: hex("6272a4"), number: hex("bd93f9"), function: hex("50fa7b"), tag: hex("ff79c6"), attr: hex("50fa7b"), accent: hex("bd93f9"), panel_bg: hex("21222c"), panel_fg: hex("f8f8f2") },
        "Solarized Dark" => Palette { bg: hex("002b36"), fg: hex("93a1a1"), gutter_bg: hex("073642"), gutter_fg: hex("586e75"), cursor: hex("93a1a1"), select_bg: hex("073642"), keyword: hex("859900"), string: hex("2aa198"), comment: hex("586e75"), number: hex("d33682"), function: hex("268bd2"), tag: hex("268bd2"), attr: hex("2aa198"), accent: hex("b58900"), panel_bg: hex("073642"), panel_fg: hex("93a1a1") },
        "Legend Light" => Palette { bg: hex("ffffff"), fg: hex("1a1a2e"), gutter_bg: hex("f0f0f5"), gutter_fg: hex("8a8aa3"), cursor: hex("1a1a2e"), select_bg: hex("b3d7ff"), keyword: hex("d73a49"), string: hex("22863a"), comment: hex("6a737d"), number: hex("e36209"), function: hex("6f42c1"), tag: hex("22863a"), attr: hex("6f42c1"), accent: hex("b58900"), panel_bg: hex("f0f0f5"), panel_fg: hex("1a1a2e") },
        _ => Palette { bg: hex("0a0d13"), fg: hex("eef2f8"), gutter_bg: hex("0e1219"), gutter_fg: hex("66738c"), cursor: hex("ffd60a"), select_bg: hex("2b4a73"), keyword: hex("ff5fd2"), string: hex("b6f09c"), comment: hex("6b7a99"), number: hex("ffb86c"), function: hex("38e1ff"), tag: hex("ff5fd2"), attr: hex("8be9fd"), accent: hex("ffd60a"), panel_bg: hex("151b2c"), panel_fg: hex("dde5f2") },
    }
}
const THEME_NAMES: [&str; 6] = ["Legend Dark", "Midnight", "Matrix", "Dracula", "Solarized Dark", "Legend Light"];

// ---------- UI styles: modern layered / liquid glass ----------
// Modern (default): floating cards on a darker base, depth from colour
// layers, subtle borders, gaps, rounded corners, no shadows.
// Liquid glass: translucent frosted cards over a soft colour backdrop
// (egui has no real backdrop blur, so blurred colour blobs behind the
// translucent panels give the frosted look), glossy bright edges,
// bigger rounding, soft shadow under floating windows.
const UI_STYLES: [(&str, &str); 2] = [("modern", "Modern layered"), ("glass", "Liquid glass")];
fn is_glass(style: &str) -> bool { style == "glass" }
fn ui_style_label(style: &str) -> &'static str {
    if is_glass(style) { "Liquid glass" } else { "Modern layered" }
}
fn alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}
fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}
impl Palette {
    /// Backdrop behind the cards (one layer below panel_bg).
    fn base(&self) -> Color32 { mix(self.panel_bg, Color32::BLACK, 0.38) }
    /// Raised layer above panel_bg (buttons, inputs, hover).
    fn raised(&self) -> Color32 { mix(self.panel_bg, self.panel_fg, 0.08) }
    fn hover(&self) -> Color32 { mix(self.panel_bg, self.panel_fg, 0.15) }
    fn border(&self) -> Color32 { mix(self.panel_bg, self.panel_fg, 0.20) }
}
/// Outer panel frame: base colour + gap so cards float with space around.
/// In glass mode it is transparent so the colour backdrop shows through.
fn gap_frame(pal: &Palette, _glass: bool) -> egui::Frame {
    let _ = pal;
    egui::Frame::none().fill(Color32::TRANSPARENT).inner_margin(7.0)
}
/// A floating card. Modern: opaque layered fill, subtle border, no shadow.
/// Glass: translucent frosted fill (editor card a touch more opaque so
/// code stays readable), glossy bright edge, bigger rounding.
fn card_frame(pal: &Palette, fill: Color32, glass: bool) -> egui::Frame {
    if glass {
        let a = if fill == pal.bg { 212 } else { 168 };
        let frosted = alpha(mix(fill, Color32::WHITE, 0.07), a);
        let edge = alpha(mix(pal.border(), Color32::WHITE, 0.55), 170);
        egui::Frame::none().fill(frosted).rounding(18.0)
            .stroke(egui::Stroke::new(1.0_f32, edge))
            .inner_margin(10.0)
    } else {
        egui::Frame::none().fill(fill).rounding(16.0)
            .stroke(egui::Stroke::new(1.0_f32, mix(pal.border(), pal.accent, 0.22)))
            .inner_margin(12.0)
    }
}
/// Glass backdrop: vertical gradient plus soft colour blobs. The blobs
/// sit behind the translucent cards, which is what reads as frosted
/// blur. Painted on the background layer every frame in glass mode.
fn paint_backdrop(ctx: &egui::Context, pal: &Palette, glass: bool) {
    let rect = ctx.screen_rect();
    let painter = ctx.layer_painter(egui::LayerId::background());
    let (ta, ba) = if glass { (0.16, 0.13) } else { (0.07, 0.05) };
    let top = mix(pal.base(), pal.accent, ta);
    let bottom = mix(pal.base(), pal.keyword, ba);
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), mix(top, pal.function, 0.25));
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), mix(bottom, pal.accent, 0.20));
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
    // soft blobs: concentric translucent circles, faintest outside
    let blobs = [
        (egui::pos2(rect.left() + rect.width() * 0.12, rect.top() + rect.height() * 0.10), pal.accent),
        (egui::pos2(rect.right() - rect.width() * 0.10, rect.top() + rect.height() * 0.28), pal.function),
        (egui::pos2(rect.left() + rect.width() * 0.55, rect.bottom() - rect.height() * 0.08), pal.keyword),
        (egui::pos2(rect.right() - rect.width() * 0.35, rect.bottom() - rect.height() * 0.35), pal.string),
    ];
    let r_max = rect.width().max(rect.height()) * 0.42;
    for (centre, colour) in blobs {
        for i in (1..=10).rev() {
            let t = i as f32 / 10.0;
            painter.circle_filled(centre, r_max * t, alpha(colour, if glass { 7 } else { 3 }));
        }
    }
    if !glass { return; }
    // glossy sheen sweeping down from the top edge
    let sheen = egui::Rect::from_min_max(rect.left_top(),
        egui::pos2(rect.right(), rect.top() + rect.height() * 0.22));
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(sheen.left_top(), alpha(Color32::WHITE, 26));
    mesh.colored_vertex(sheen.right_top(), alpha(Color32::WHITE, 10));
    mesh.colored_vertex(sheen.right_bottom(), alpha(Color32::WHITE, 0));
    mesh.colored_vertex(sheen.left_bottom(), alpha(Color32::WHITE, 0));
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
}
fn apply_ui_style(ctx: &egui::Context, pal: &Palette, glass: bool) {
    let lum = 0.2126 * pal.panel_bg.r() as f32
        + 0.7152 * pal.panel_bg.g() as f32
        + 0.0722 * pal.panel_bg.b() as f32;
    let mut v = if lum > 150.0 { egui::Visuals::light() } else { egui::Visuals::dark() };
    if glass {
        v.panel_fill = Color32::TRANSPARENT;
        v.window_fill = alpha(mix(pal.panel_bg, Color32::WHITE, 0.07), 188);
        v.faint_bg_color = alpha(pal.raised(), 130);
        v.extreme_bg_color = alpha(pal.bg, 205);
        v.code_bg_color = alpha(pal.raised(), 150);
    } else {
        v.panel_fill = Color32::TRANSPARENT;
        v.window_fill = pal.panel_bg;
        v.faint_bg_color = pal.raised();
        v.extreme_bg_color = pal.bg;
        v.code_bg_color = pal.raised();
    }
    v.hyperlink_color = pal.accent;
    v.selection.bg_fill = pal.select_bg;
    v.selection.stroke = egui::Stroke::new(1.0_f32, pal.accent);
    if glass {
        v.window_rounding = egui::Rounding::same(20.0);
        v.menu_rounding = egui::Rounding::same(16.0);
        // glossy bright edge, like light catching the rim of the glass
        v.window_stroke = egui::Stroke::new(1.0_f32,
            alpha(mix(pal.border(), Color32::WHITE, 0.60), 190));
        let soft = egui::Shadow { offset: egui::vec2(0.0, 10.0), blur: 28.0,
            spread: 0.0, color: alpha(Color32::BLACK, 95) };
        v.window_shadow = soft;
        v.popup_shadow = soft;
    } else {
        v.window_rounding = egui::Rounding::same(18.0);
        v.menu_rounding = egui::Rounding::same(14.0);
        v.window_stroke = egui::Stroke::new(1.0_f32, pal.border());
        v.window_shadow = egui::Shadow::NONE;
        v.popup_shadow = egui::Shadow::NONE;
    }
    v.window_highlight_topmost = false;
    let r = egui::Rounding::same(if glass { 13.0 } else { 11.0 });
    v.widgets.noninteractive.bg_fill = pal.raised();
    v.widgets.noninteractive.weak_bg_fill = pal.raised();
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, pal.border());
    v.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, pal.panel_fg);
    v.widgets.noninteractive.rounding = r;
    v.widgets.inactive.bg_fill = pal.raised();
    v.widgets.inactive.weak_bg_fill = pal.raised();
    v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, pal.border());
    v.widgets.inactive.fg_stroke = egui::Stroke::new(1.0_f32, pal.panel_fg);
    v.widgets.inactive.rounding = r;
    v.widgets.hovered.bg_fill = mix(pal.hover(), pal.accent, 0.14);
    v.widgets.hovered.weak_bg_fill = mix(pal.hover(), pal.accent, 0.14);
    v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, mix(pal.border(), pal.accent, 0.45));
    v.widgets.hovered.fg_stroke = egui::Stroke::new(1.0_f32, pal.panel_fg);
    v.widgets.hovered.rounding = r;
    v.widgets.active.bg_fill = mix(pal.panel_bg, pal.accent, 0.34);
    v.widgets.active.weak_bg_fill = mix(pal.panel_bg, pal.accent, 0.34);
    v.widgets.active.bg_stroke = egui::Stroke::new(1.0_f32, pal.accent);
    v.widgets.active.fg_stroke = egui::Stroke::new(1.0_f32, pal.accent);
    v.widgets.active.rounding = r;
    v.widgets.open = v.widgets.hovered;
    if glass {
        // widgets become frosted too, with a glossy hover edge
        for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive] {
            w.bg_fill = alpha(mix(pal.raised(), Color32::WHITE, 0.08), 140);
            w.weak_bg_fill = alpha(mix(pal.raised(), Color32::WHITE, 0.08), 110);
            w.bg_stroke = egui::Stroke::new(1.0_f32,
                alpha(mix(pal.border(), Color32::WHITE, 0.45), 150));
        }
        for w in [&mut v.widgets.hovered, &mut v.widgets.open] {
            w.bg_fill = alpha(mix(pal.hover(), Color32::WHITE, 0.12), 185);
            w.weak_bg_fill = alpha(mix(pal.hover(), Color32::WHITE, 0.12), 160);
            w.bg_stroke = egui::Stroke::new(1.0_f32,
                alpha(mix(pal.accent, Color32::WHITE, 0.45), 210));
        }
        v.widgets.active.bg_fill = alpha(mix(pal.panel_bg, pal.accent, 0.30), 195);
        v.widgets.active.weak_bg_fill = alpha(mix(pal.panel_bg, pal.accent, 0.30), 175);
    }
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(10.0, 7.0);
        s.spacing.button_padding = egui::vec2(13.0, 6.0);
        s.spacing.scroll.floating = true;
        s.spacing.scroll.bar_width = 10.0;
        s.text_styles.insert(egui::TextStyle::Heading,
            FontId::proportional(21.0));
        s.text_styles.insert(egui::TextStyle::Body,
            FontId::proportional(14.0));
        s.text_styles.insert(egui::TextStyle::Button,
            FontId::proportional(14.0));
        s.text_styles.insert(egui::TextStyle::Small,
            FontId::proportional(12.0));
        s.spacing.window_margin = egui::Margin::same(12.0);
        s.spacing.menu_margin = egui::Margin::symmetric(10.0, 8.0);
        s.spacing.indent = 18.0;
        s.spacing.interact_size = egui::vec2(44.0, 27.0);
    });
}
const COLOUR_KEYS: [&str; 16] = ["bg","fg","gutter_bg","gutter_fg","cursor","select_bg","keyword","string","comment","number","function","tag","attr","accent","panel_bg","panel_fg"];
impl Palette {
    fn get(&self, k: &str) -> Color32 {
        match k { "bg"=>self.bg,"fg"=>self.fg,"gutter_bg"=>self.gutter_bg,"gutter_fg"=>self.gutter_fg,
            "cursor"=>self.cursor,"select_bg"=>self.select_bg,"keyword"=>self.keyword,"string"=>self.string,
            "comment"=>self.comment,"number"=>self.number,"function"=>self.function,"tag"=>self.tag,
            "attr"=>self.attr,"accent"=>self.accent,"panel_bg"=>self.panel_bg,_=>self.panel_fg }
    }
    fn set(&mut self, k: &str, c: Color32) {
        match k { "bg"=>self.bg=c,"fg"=>self.fg=c,"gutter_bg"=>self.gutter_bg=c,"gutter_fg"=>self.gutter_fg=c,
            "cursor"=>self.cursor=c,"select_bg"=>self.select_bg=c,"keyword"=>self.keyword=c,"string"=>self.string=c,
            "comment"=>self.comment=c,"number"=>self.number=c,"function"=>self.function=c,"tag"=>self.tag=c,
            "attr"=>self.attr=c,"accent"=>self.accent=c,"panel_bg"=>self.panel_bg=c,_=>self.panel_fg=c }
    }
}

// ---------- config ----------
#[derive(Clone)]
struct Config {
    theme: String, ui_style: String, custom: HashMap<String, String>, font_size: f32, font_file: String,
    tab_width: usize, indent_spaces: bool, line_numbers: bool, word_wrap: bool,
    auto_indent: bool, show_output: bool, output_height: f32,
    keys: HashMap<String, String>, run_commands: HashMap<String, String>,
    recent: Vec<String>,
}
const ACTIONS: [(&str, &str, &str); 25] = [
    ("new","New tab","ctrl+n"), ("open","Open file","ctrl+o"), ("save","Save","ctrl+s"),
    ("save_as","Save as","ctrl+shift+s"), ("close_tab","Close tab","ctrl+w"), ("quit","Quit","ctrl+q"),
    ("find","Find","ctrl+f"), ("replace","Replace","ctrl+h"), ("goto_line","Go to line","ctrl+g"),
    ("run","Run","f5"), ("run_alt","Run (alt)","ctrl+r"), ("stop_run","Stop run","shift+f5"),
    ("comment","Toggle comment","ctrl+/"), ("zoom_in","Zoom in","ctrl+="),
    ("zoom_out","Zoom out","ctrl+-"), ("zoom_reset","Zoom reset","ctrl+0"),
    ("settings","Settings","ctrl+,"), ("next_tab","Next tab","ctrl+tab"),
    ("duplicate_line","Duplicate line","ctrl+d"), ("output_toggle","Toggle output","ctrl+j"),
    ("cut","Cut","ctrl+x"), ("copy","Copy","ctrl+c"), ("paste","Paste","ctrl+v"),
    ("select_all","Select all","ctrl+a"), ("update","Update from GitHub","ctrl+u"),
];
const UPDATE_REPO: &str = "mathurMaster47/LegendType";
impl Default for Config {
    fn default() -> Self {
        Config { theme: "Legend Dark".into(), ui_style: "modern".into(), custom: HashMap::new(), font_size: 14.0,
            font_file: String::new(), tab_width: 4, indent_spaces: true, line_numbers: true,
            word_wrap: false, auto_indent: true, show_output: true, output_height: 170.0,
            keys: ACTIONS.iter().map(|(a,_,d)| (a.to_string(), d.to_string())).collect(),
            run_commands: HashMap::new(), recent: Vec::new() }
    }
}
fn config_path() -> PathBuf {
    let base = std::env::var("XDG_CONFIG_HOME").map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".config"));
    base.join("legend-type").join("config.txt")
}
impl Config {
    fn load() -> Self {
        let mut c = Config::default();
        if let Ok(text) = std::fs::read_to_string(config_path()) {
            for line in text.lines() {
                let Some((k, v)) = line.split_once('=') else { continue };
                let (k, v) = (k.trim(), v.trim());
                match k {
                    "theme" => c.theme = v.into(),
                    "ui_style" => c.ui_style = if is_glass(v) { "glass".into() } else { "modern".into() },
                    "font_size" => c.font_size = v.parse().unwrap_or(14.0),
                    "font_file" => c.font_file = v.into(),
                    "tab_width" => c.tab_width = v.parse().unwrap_or(4),
                    "indent_spaces" => c.indent_spaces = v == "true",
                    "line_numbers" => c.line_numbers = v == "true",
                    "word_wrap" => c.word_wrap = v == "true",
                    "auto_indent" => c.auto_indent = v == "true",
                    "show_output" => c.show_output = v == "true",
                    "output_height" => c.output_height = v.parse().unwrap_or(170.0),
                    _ => {
                        if let Some(x) = k.strip_prefix("colour.") { c.custom.insert(x.into(), v.into()); }
                        else if let Some(x) = k.strip_prefix("key.") { c.keys.insert(x.into(), v.into()); }
                        else if let Some(x) = k.strip_prefix("run.") { c.run_commands.insert(x.into(), v.into()); }
                        else if k == "recent" { c.recent.push(v.into()); }
                    }
                }
            }
        }
        c
    }
    fn save(&self) {
        let p = config_path();
        if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); }
        let mut s = format!("theme={}\nui_style={}\nfont_size={}\nfont_file={}\ntab_width={}\nindent_spaces={}\nline_numbers={}\nword_wrap={}\nauto_indent={}\nshow_output={}\noutput_height={}\n",
            self.theme, self.ui_style, self.font_size, self.font_file, self.tab_width, self.indent_spaces,
            self.line_numbers, self.word_wrap, self.auto_indent, self.show_output, self.output_height);
        for (k, v) in &self.custom { s += &format!("colour.{k}={v}\n"); }
        for (k, v) in &self.keys { s += &format!("key.{k}={v}\n"); }
        for (k, v) in &self.run_commands { if !v.trim().is_empty() { s += &format!("run.{k}={v}\n"); } }
        for r in &self.recent { s += &format!("recent={r}\n"); }
        let _ = std::fs::write(p, s);
    }
    fn palette(&self) -> Palette {
        let mut p = theme_palette(&self.theme);
        for (k, v) in &self.custom { p.set(k, hex(v)); }
        p
    }
}

// ---------- keybindings ----------
fn parse_key(s: &str) -> Option<(Modifiers, Key)> {
    let mut m = Modifiers::NONE; let mut key = None;
    for part in s.to_lowercase().split('+') {
        match part.trim() {
            "ctrl" | "control" => m.ctrl = true,
            "shift" => m.shift = true,
            "alt" => m.alt = true,
            "cmd" | "command" | "super" => m.command = true,
            other => key = key_from_name(other),
        }
    }
    key.map(|k| (m, k))
}
fn key_from_name(s: &str) -> Option<Key> {
    use Key::*;
    Some(match s {
        "a"=>A,"b"=>B,"c"=>C,"d"=>D,"e"=>E,"f"=>F,"g"=>G,"h"=>H,"i"=>I,"j"=>J,"k"=>K,"l"=>L,
        "m"=>M,"n"=>N,"o"=>O,"p"=>P,"q"=>Q,"r"=>R,"s"=>S,"t"=>T,"u"=>U,"v"=>V,"w"=>W,"x"=>X,
        "y"=>Y,"z"=>Z,"0"=>Num0,"1"=>Num1,"2"=>Num2,"3"=>Num3,"4"=>Num4,"5"=>Num5,"6"=>Num6,
        "7"=>Num7,"8"=>Num8,"9"=>Num9,"f1"=>F1,"f2"=>F2,"f3"=>F3,"f4"=>F4,"f5"=>F5,"f6"=>F6,
        "f7"=>F7,"f8"=>F8,"f9"=>F9,"f10"=>F10,"f11"=>F11,"f12"=>F12,"tab"=>Tab,"enter"=>Enter,
        "escape"|"esc"=>Escape,"space"=>Space,"backspace"=>Backspace,"delete"=>Delete,
        "/"| "slash"=>Slash, ","|"comma"=>Comma, "."|"period"=>Period, "="|"plus"|"equals"=>Equals,
        "-"|"minus"=>Minus, ";"|"semicolon"=>Semicolon, "'"|"quote"=>Quote,
        "["|"openbracket"=>OpenBracket, "]"|"closebracket"=>CloseBracket,
        _ => return None,
    })
}
fn key_name(k: Key) -> String {
    format!("{:?}", k).to_lowercase()
        .replace("num", "").replace("slash", "/").replace("comma", ",")
        .replace("period", ".").replace("equals", "=").replace("minus", "-")
}

// ---------- languages ----------
fn language_for(path: Option<&Path>) -> &'static str {
    let Some(p) = path else { return "Python" };
    match p.file_name().and_then(|n| n.to_str()).unwrap_or("") {
        "Makefile" | "Dockerfile" | ".bashrc" | ".zshrc" => return "Shell",
        _ => {}
    }
    match p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase().as_str() {
        "py"|"pyw" => "Python", "js"|"mjs"|"jsx" => "JavaScript", "ts"|"tsx" => "TypeScript",
        "html"|"htm" => "HTML", "css"|"scss" => "CSS", "rs" => "Rust",
        "c"|"h" => "C", "cpp"|"cc"|"hpp" => "C++", "sh"|"bash"|"zsh" => "Shell",
        "json" => "JSON", "md"|"markdown" => "Markdown", "java" => "Java", "go" => "Go",
        "rb" => "Ruby", "php" => "PHP", "lua" => "Lua", "sql" => "SQL",
        "yaml"|"yml" => "YAML", "toml" => "TOML", "xml" => "XML", "ini"|"cfg" => "INI",
        _ => "Text",
    }
}
const ALL_LANGS: [&str; 20] = ["Python","JavaScript","TypeScript","HTML","CSS","Rust","C","C++","Shell","JSON","Markdown","Java","Go","Ruby","PHP","Lua","SQL","YAML","TOML","Text"];
fn keywords(lang: &str) -> &'static str {
    match lang {
        "Python" => "and as assert async await break class continue def del elif else except finally for from global if import in is lambda nonlocal not or pass raise return try while with yield True False None print len range str int float list dict set tuple bool type isinstance super self",
        "JavaScript" => "const let var function return if else for while do switch case break continue new class extends super this typeof instanceof in of try catch finally throw async await yield import export from default delete void null undefined true false console",
        "TypeScript" => "const let var function return if else for while switch case break continue new class extends implements interface type enum namespace public private protected readonly abstract async await import export from default null undefined true false this typeof instanceof in of try catch throw",
        "Rust" => "fn let mut const static ref move return if else match for while loop break continue struct enum impl trait pub use mod crate self Self super where async await dyn box type unsafe extern true false Some None Ok Err println vec",
        "C" => "int char void float double long short unsigned signed const static struct union enum typedef return if else for while do switch case break continue sizeof extern volatile NULL printf scanf malloc free",
        "C++" => "int char void float double long short unsigned const static struct class public private protected virtual template typename namespace using return if else for while do switch case break continue new delete this nullptr true false cout cin endl std",
        "Java" => "public private protected class interface extends implements static final void int long double float boolean char byte short new return if else for while do switch case break continue try catch finally throw throws this super null true false System String",
        "Go" => "func var const type struct interface map chan go defer return if else for range switch case break continue select package import nil true false fmt string int bool error make len append",
        "Shell" => "if then else elif fi for while do done case esac function return echo exit local export source in set shift",
        "Ruby" => "def end class module if elsif else unless while until for return yield require puts nil true false self begin rescue ensure then do",
        "PHP" => "function return if else elseif while for foreach as switch case break continue class public private protected static new echo null true false try catch throw use namespace",
        "Lua" => "local function end if then else elseif while do for in return break repeat until nil true false and or not print pairs ipairs require",
        "SQL" => "SELECT FROM WHERE INSERT INTO VALUES UPDATE SET DELETE CREATE TABLE DROP ALTER JOIN LEFT RIGHT INNER OUTER ON GROUP BY ORDER HAVING LIMIT AS AND OR NOT NULL PRIMARY KEY",
        "CSS" => "important media keyframes from to",
        _ => "",
    }
}
fn comment_prefix(lang: &str) -> &'static str {
    match lang {
        "Python"|"Shell"|"Ruby"|"YAML"|"TOML"|"INI" => "#",
        "SQL"|"Lua" => "--",
        _ => "//",
    }
}
fn run_argv(path: &Path, overrides: &HashMap<String, String>) -> Result<Vec<String>, String> {
    let lang = language_for(Some(path));
    if let Some(cmd) = overrides.get(lang).filter(|c| !c.trim().is_empty()) {
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        let filled = cmd.replace("{file}", &path.display().to_string())
            .replace("{dir}", &path.parent().map(|p| p.display().to_string()).unwrap_or_default())
            .replace("{name}", stem);
        return Ok(vec!["sh".into(), "-c".into(), filled]);
    }
    let f = path.display().to_string();
    let exe = path.with_extension("").display().to_string();
    let argv: Vec<String> = match lang {
        "Python" => vec!["python3".into(), f],
        "JavaScript" => vec!["node".into(), f],
        "TypeScript" => vec!["npx".into(), "tsx".into(), f],
        "Shell" => vec!["bash".into(), f],
        "Rust" => vec!["sh".into(), "-c".into(), format!("rustc '{f}' -o '{exe}' && '{exe}'")],
        "C" => vec!["sh".into(), "-c".into(), format!("gcc '{f}' -o '{exe}' && '{exe}'")],
        "C++" => vec!["sh".into(), "-c".into(), format!("g++ '{f}' -o '{exe}' && '{exe}'")],
        "Go" => vec!["go".into(), "run".into(), f],
        "Ruby" => vec!["ruby".into(), f],
        "PHP" => vec!["php".into(), f],
        "Lua" => vec!["lua".into(), f],
        "Java" => vec!["sh".into(), "-c".into(), format!("cd '{}' && javac '{}' && java '{}'",
            path.parent().map(|p| p.display().to_string()).unwrap_or_default(),
            path.file_name().and_then(|n| n.to_str()).unwrap_or(""),
            path.file_stem().and_then(|s| s.to_str()).unwrap_or(""))],
        "JSON" => vec!["python3".into(), "-m".into(), "json.tool".into(), f],
        "HTML" => vec!["xdg-open".into(), f],
        _ => return Err(format!("No runner for {lang} - set one in Settings -> Run commands.")),
    };
    Ok(argv)
}

// ---------- syntax highlighting ----------

/// Map galley rows to logical line numbers. A row starts a new logical line
/// if it is the first row or the previous row ended with a newline; wrapped
/// continuation rows get no number. Returns (row_index, line_number) pairs.
/// Painting numbers from the TextEdit galley (instead of a separate Label,
/// whose height clipped partway inside the ScrollArea) keeps the gutter
/// aligned with the text all the way down, wrapped or not.
fn line_number_rows(ends_with_newline: &[bool]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut line = 1usize;
    for (i, _) in ends_with_newline.iter().enumerate() {
        if i == 0 || ends_with_newline[i - 1] {
            out.push((i, line));
            line += 1;
        }
    }
    out
}

fn highlight_job(text: &str, lang: &str, pal: &Palette, size: f32, wrap: f32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob { wrap: egui::text::TextWrapping { max_width: wrap, ..Default::default() }, ..Default::default() };
    let kw: std::collections::HashSet<&str> = keywords(lang).split_whitespace().collect();
    let fmt = |c: Color32, italic: bool| TextFormat {
        font_id: FontId::monospace(size), color: c, italics: italic,
        line_height: Some(size * 1.35), ..Default::default()
    };
    for (li, line) in text.split('\n').enumerate() {
        if li > 0 { job.append("\n", 0.0, fmt(pal.fg, false)); }
        if lang == "Markdown" && line.trim_start().starts_with('#') {
            job.append(line, 0.0, fmt(pal.keyword, false)); continue;
        }
        let chars: Vec<char> = line.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let rest: String = chars[i..].iter().collect();
            // comments
            let is_comment = (rest.starts_with('#') && matches!(lang, "Python"|"Shell"|"Ruby"|"YAML"|"TOML"|"INI"))
                || (rest.starts_with("//") && matches!(lang, "JavaScript"|"TypeScript"|"Rust"|"C"|"C++"|"Java"|"Go"|"PHP"|"CSS"))
                || (rest.starts_with("--") && matches!(lang, "SQL"|"Lua"))
                || (rest.starts_with("<!--") && matches!(lang, "HTML"|"XML"));
            if is_comment {
                job.append(&rest, 0.0, fmt(pal.comment, true)); break;
            }
            if rest.starts_with("/*") && matches!(lang, "CSS"|"C"|"C++"|"Java"|"JavaScript"|"TypeScript"|"Rust"|"Go"|"PHP") {
                let end = rest.find("*/").map(|e| e + 2).unwrap_or(rest.len());
                job.append(&rest[..end], 0.0, fmt(pal.comment, true));
                i += rest[..end].chars().count(); continue;
            }
            let ch = chars[i];
            if ch == '"' || ch == '\'' || ch == '`' {
                let mut j = i + 1;
                while j < chars.len() {
                    if chars[j] == '\\' { j += 2; continue; }
                    if chars[j] == ch { j += 1; break; }
                    j += 1;
                }
                let s: String = chars[i..j.min(chars.len())].iter().collect();
                job.append(&s, 0.0, fmt(pal.string, false)); i = j; continue;
            }
            if ch.is_ascii_digit() {
                let mut j = i;
                while j < chars.len() && (chars[j].is_alphanumeric() || chars[j] == '.' || chars[j] == '_') { j += 1; }
                let s: String = chars[i..j].iter().collect();
                job.append(&s, 0.0, fmt(pal.number, false)); i = j; continue;
            }
            if ch == '<' && matches!(lang, "HTML"|"XML") {
                let mut j = i + 1;
                if j < chars.len() && chars[j] == '/' { j += 1; }
                while j < chars.len() && (chars[j].is_alphanumeric() || chars[j] == '-') { j += 1; }
                let s: String = chars[i..j].iter().collect();
                job.append(&s, 0.0, fmt(pal.tag, false)); i = j; continue;
            }
            if ch.is_alphabetic() || ch == '_' {
                let mut j = i;
                while j < chars.len() && (chars[j].is_alphanumeric() || chars[j] == '_') { j += 1; }
                let word: String = chars[i..j].iter().collect();
                let next = chars.get(j).copied();
                let colour = if kw.contains(word.as_str()) { pal.keyword }
                    else if next == Some('(') { pal.function }
                    else if next == Some('=') && matches!(lang, "HTML"|"XML") { pal.attr }
                    else if next == Some(':') && matches!(lang, "CSS"|"JSON"|"YAML") { pal.attr }
                    else { pal.fg };
                job.append(&word, 0.0, fmt(colour, false)); i = j; continue;
            }
            job.append(&ch.to_string(), 0.0, fmt(pal.fg, false)); i += 1;
        }
    }
    job
}

// ---------- app ----------
struct Doc { path: Option<PathBuf>, text: String, saved_text: String }
impl Doc {
    fn dirty(&self) -> bool { self.text != self.saved_text }
    fn title(&self) -> String {
        let name = self.path.as_ref().and_then(|p| p.file_name()).and_then(|n| n.to_str()).unwrap_or("Untitled");
        format!("{}{}", if self.dirty() { "*  " } else { "" }, name)
    }
    fn lang(&self) -> &'static str { language_for(self.path.as_deref()) }
}

enum Dialog { None, Open, SaveAs, Settings, Find, Replace, Goto, ConfirmClose(usize), ConfirmQuit }
struct App {
    cfg: Config, docs: Vec<Doc>, active: usize, dialog: Dialog,
    editor_focus_pending: bool,
    output: String, child: Option<Child>, out_rx: Option<Receiver<String>>,
    chooser_dir: PathBuf, chooser_name: String,
    find_text: String, replace_text: String, find_msg: String, goto_text: String,
    settings_tab: usize, capturing: Option<String>, status_msg: String,
    cursor_line: usize, cursor_col: usize,
}
impl App {
    fn new(cc: &eframe::CreationContext<'_>, files: Vec<String>) -> Self {
        let cfg = Config::load();
        // try to load a nicer monospace font (JetBrainsMono Nerd Font on the Chromebook)
        let candidates = [
            cfg.font_file.clone(),
            format!("{}/.local/share/fonts/JetBrainsMonoNerdFont-Regular.ttf", std::env::var("HOME").unwrap_or_default()),
            format!("{}/.fonts/JetBrainsMonoNerdFont-Regular.ttf", std::env::var("HOME").unwrap_or_default()),
            "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf".into(),
        ];
        for cand in candidates.iter().filter(|c| !c.is_empty()) {
            if let Ok(bytes) = std::fs::read(cand) {
                let mut fonts = egui::FontDefinitions::default();
                fonts.font_data.insert("legend-mono".into(),
                    egui::FontData::from_owned(bytes).into());
                fonts.families.entry(egui::FontFamily::Monospace).or_default()
                    .insert(0, "legend-mono".into());
                // Also as a fallback for proportional UI text, so glyphs the
                // default UI font lacks do not render as tofu boxes.
                fonts.families.entry(egui::FontFamily::Proportional).or_default()
                    .push("legend-mono".into());
                cc.egui_ctx.set_fonts(fonts);
                break;
            }
        }
        let mut app = App { cfg, docs: Vec::new(), active: 0, dialog: Dialog::None,
            editor_focus_pending: true,
            output: String::new(), child: None, out_rx: None,
            chooser_dir: std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/")),
            chooser_name: String::new(), find_text: String::new(), replace_text: String::new(),
            find_msg: String::new(), goto_text: String::new(), settings_tab: 0,
            capturing: None, status_msg: String::new(), cursor_line: 1, cursor_col: 1 };
        if files.is_empty() {
            app.docs.push(Doc { path: None,
                text: "# Legend Type - zero AI, everything configurable (Ctrl+, for Settings)\n# F5 or Ctrl+R runs this file. Ctrl+U updates from GitHub.\n\nprint('legends never die...')\n".into(),
                saved_text: String::new() });
            app.docs[0].saved_text = app.docs[0].text.clone();
        } else {
            for f in files { app.open_path(PathBuf::from(f)); }
            if app.docs.is_empty() { app.new_doc(); }
        }
        app
    }
    fn new_doc(&mut self) {
        self.docs.push(Doc { path: None, text: String::new(), saved_text: String::new() });
        self.active = self.docs.len() - 1;
        self.editor_focus_pending = true;
    }
    fn open_path(&mut self, path: PathBuf) {
        if let Some(i) = self.docs.iter().position(|d| d.path.as_deref() == Some(path.as_path())) {
            self.active = i; self.editor_focus_pending = true; return;
        }
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                // replace a pristine untitled tab
                if self.docs.len() == 1 && self.docs[0].path.is_none() && !self.docs[0].dirty() {
                    self.docs.clear();
                }
                self.docs.push(Doc { path: Some(path.clone()), saved_text: text.clone(), text });
                self.active = self.docs.len() - 1;
                self.editor_focus_pending = true;
                let p = path.display().to_string();
                self.cfg.recent.retain(|r| r != &p);
                self.cfg.recent.insert(0, p);
                self.cfg.recent.truncate(12);
                self.cfg.save();
            }
            Err(e) => self.status_msg = format!("Could not open {}: {e}", path.display()),
        }
    }
    fn save_active(&mut self) -> bool {
        let Some(path) = self.docs[self.active].path.clone() else {
            self.dialog = Dialog::SaveAs;
            self.chooser_name = "untitled.py".into();
            return false;
        };
        self.write_doc(self.active, path)
    }
    fn write_doc(&mut self, idx: usize, path: PathBuf) -> bool {
        match std::fs::write(&path, &self.docs[idx].text) {
            Ok(()) => {
                self.docs[idx].saved_text = self.docs[idx].text.clone();
                self.docs[idx].path = Some(path.clone());
                self.status_msg = format!("Saved {}", path.display());
                let p = path.display().to_string();
                self.cfg.recent.retain(|r| r != &p);
                self.cfg.recent.insert(0, p); self.cfg.recent.truncate(12); self.cfg.save();
                true
            }
            Err(e) => { self.status_msg = format!("Save failed: {e}"); false }
        }
    }
    fn run_active(&mut self) {
        if self.docs[self.active].dirty() || self.docs[self.active].path.is_none() {
            if !self.save_active() { return; }
        }
        let path = self.docs[self.active].path.clone().unwrap();
        self.cfg.show_output = true;
        self.output.clear();
        match run_argv(&path, &self.cfg.run_commands) {
            Err(msg) => self.output = msg + "\n",
            Ok(argv) => {
                self.output = format!("$ {}\n", argv.join(" "));
                self.stop_child();
                match Command::new(&argv[0]).args(&argv[1..])
                    .current_dir(path.parent().unwrap_or(Path::new("/")))
                    .stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()
                {
                    Ok(mut child) => {
                        let (tx, rx) = channel();
                        for pipe in [child.stdout.take().map(|p| Box::new(p) as Box<dyn std::io::Read + Send>),
                                     child.stderr.take().map(|p| Box::new(p) as Box<dyn std::io::Read + Send>)]
                            .into_iter().flatten() {
                            let tx = tx.clone();
                            std::thread::spawn(move || {
                                for line in BufReader::new(pipe).lines() {
                                    if let Ok(l) = line { let _ = tx.send(l + "\n"); }
                                }
                            });
                        }
                        self.child = Some(child); self.out_rx = Some(rx);
                    }
                    Err(e) => self.output += &format!("Failed to start '{}': {e}\nIs it installed? Set a run command in Settings -> Run commands.\n", argv[0]),
                }
            }
        }
    }
    fn stop_child(&mut self) {
        if let Some(mut c) = self.child.take() { let _ = c.kill(); let _ = c.wait(); }
    }
    fn update_from_github(&mut self) {
        self.cfg.show_output = true;
        self.output = format!("Checking {UPDATE_REPO} for updates (you have v{VERSION})...\n");
        let (tx, rx) = channel();
        self.out_rx = Some(rx);
        std::thread::spawn(move || {
            let send = |s: String| { let _ = tx.send(s); };
            let fetch = |url: &str| -> Option<String> {
                Command::new("curl").args(["-fsSL", "--max-time", "20", url]).output().ok()
                    .filter(|o| o.status.success())
                    .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
            };
            let version_url = format!("https://raw.githubusercontent.com/{UPDATE_REPO}/main/VERSION");
            let Some(remote) = fetch(&version_url) else {
                send(format!("Could not reach {UPDATE_REPO} (repo not created yet, or no network).\nCreate the repo, push this source with a VERSION file, then Ctrl+U works.\n"));
                return;
            };
            let remote = remote.trim().to_string();
            if remote == VERSION {
                send(format!("Already up to date (v{VERSION}).\n")); return;
            }
            send(format!("Update available: v{VERSION} -> v{remote}. Downloading source...\n"));
            let tmp = std::env::temp_dir().join("legend-type-update");
            let _ = std::fs::remove_dir_all(&tmp);
            let _ = std::fs::create_dir_all(&tmp);
            let tarball = format!("https://codeload.github.com/{UPDATE_REPO}/tar.gz/refs/heads/main");
            let steps: Vec<(String, Vec<String>)> = vec![
                ("download".into(), vec!["sh".into(), "-c".into(),
                    format!("curl -fsSL '{tarball}' | tar -xz -C '{}' --strip-components=1", tmp.display())]),
                ("build (this takes a minute)".into(), vec!["sh".into(), "-c".into(),
                    format!("cd '{}' && export PATH=\"$HOME/.cargo/bin:$PATH\" && cargo build --release", tmp.display())]),
            ];
            for (label, argv) in steps {
                send(format!("{label}...\n"));
                match Command::new(&argv[0]).args(&argv[1..]).output() {
                    Ok(o) if o.status.success() => {}
                    Ok(o) => { send(format!("{label} failed:\n{}\n", String::from_utf8_lossy(&o.stderr))); return; }
                    Err(e) => { send(format!("{label} failed: {e}\n")); return; }
                }
            }
            let built = tmp.join("target/release/legend-type");
            let dest = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("legend-type"));
            let backup = dest.with_extension("old");
            let _ = std::fs::copy(&dest, &backup);
            match std::fs::copy(&built, &dest) {
                Ok(_) => {
                    #[cfg(unix)]
                    { use std::os::unix::fs::PermissionsExt;
                      let _ = std::fs::set_permissions(&dest, std::fs::Permissions::from_mode(0o755)); }
                    send(format!("Updated to v{remote}. Quit (Ctrl+Q) and reopen Legend Type to use it.\n"));
                }
                Err(e) => send(format!("Could not replace {}: {e}\nNew binary is at {}\n", dest.display(), built.display())),
            }
        });
    }
    fn toggle_comment(&mut self) {
        let doc = &mut self.docs[self.active];
        let prefix = comment_prefix(doc.lang());
        let line_idx = self.cursor_line.saturating_sub(1);
        let mut lines: Vec<String> = doc.text.split('\n').map(|s| s.to_string()).collect();
        if line_idx < lines.len() {
            let l = &lines[line_idx];
            lines[line_idx] = if l.trim_start().starts_with(prefix) {
                l.replacen(&format!("{prefix} "), "", 1).replacen(prefix, "", 1)
            } else { format!("{prefix} {l}") };
            doc.text = lines.join("\n");
        }
    }
    fn duplicate_line(&mut self) {
        let doc = &mut self.docs[self.active];
        let line_idx = self.cursor_line.saturating_sub(1);
        let mut lines: Vec<String> = doc.text.split('\n').map(|s| s.to_string()).collect();
        if line_idx < lines.len() {
            let l = lines[line_idx].clone();
            lines.insert(line_idx + 1, l);
            doc.text = lines.join("\n");
        }
    }
    fn do_action(&mut self, action: &str, ctx: &egui::Context) {
        match action {
            "new" => self.new_doc(),
            "open" => { self.dialog = Dialog::Open; }
            "save" => { self.save_active(); }
            "save_as" => {
                self.chooser_name = self.docs[self.active].path.as_ref()
                    .and_then(|p| p.file_name()).and_then(|n| n.to_str()).unwrap_or("untitled.py").into();
                self.dialog = Dialog::SaveAs;
            }
            "close_tab" => {
                if self.docs[self.active].dirty() { self.dialog = Dialog::ConfirmClose(self.active); }
                else { self.close_doc(self.active); }
            }
            "quit" => {
                if self.docs.iter().any(|d| d.dirty()) { self.dialog = Dialog::ConfirmQuit; }
                else { ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
            }
            "find" => self.dialog = Dialog::Find,
            "replace" => self.dialog = Dialog::Replace,
            "goto_line" => self.dialog = Dialog::Goto,
            "run" | "run_alt" => self.run_active(),
            "stop_run" => { self.stop_child(); self.output += "[stopped]\n"; }
            "comment" => self.toggle_comment(),
            "duplicate_line" => self.duplicate_line(),
            "zoom_in" => { self.cfg.font_size = (self.cfg.font_size + 1.0).min(40.0); self.cfg.save(); }
            "zoom_out" => { self.cfg.font_size = (self.cfg.font_size - 1.0).max(7.0); self.cfg.save(); }
            "zoom_reset" => { self.cfg.font_size = 14.0; self.cfg.save(); }
            "settings" => self.dialog = Dialog::Settings,
            "next_tab" => { if !self.docs.is_empty() { self.active = (self.active + 1) % self.docs.len(); self.editor_focus_pending = true; } }
            "output_toggle" => { self.cfg.show_output = !self.cfg.show_output; self.cfg.save(); }
            "update" => self.update_from_github(),
            // cut/copy/paste/select_all: egui TextEdit handles natively with its own
            // bindings; if rebound away from defaults we still let egui do the work
            // when the default combo is pressed (handled by not consuming them here).
            _ => {}
        }
    }
    fn close_doc(&mut self, idx: usize) {
        if idx < self.docs.len() { self.docs.remove(idx); }
        if self.docs.is_empty() { self.new_doc(); }
        self.active = self.active.min(self.docs.len() - 1);
        self.editor_focus_pending = true;
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // drain run/update output
        if let Some(rx) = &self.out_rx {
            let mut got = false;
            while let Ok(s) = rx.try_recv() { self.output += &s; got = true; }
            if got { ctx.request_repaint(); }
        }
        if let Some(child) = &mut self.child {
            if let Ok(Some(status)) = child.try_wait() {
                self.output += &format!("\n[finished, exit code {}]\n", status.code().unwrap_or(-1));
                self.child = None;
            }
        }
        let pal = self.cfg.palette();
        let glass = is_glass(&self.cfg.ui_style);
        apply_ui_style(ctx, &pal, glass);
        paint_backdrop(ctx, &pal, glass);

        // keybindings (skip while capturing a new binding in Settings)
        if self.capturing.is_none() {
            let mut fired: Option<String> = None;
            for (action, _, _) in ACTIONS {
                if matches!(action, "cut"|"copy"|"paste"|"select_all") { continue; }
                if let Some(seq) = self.cfg.keys.get(action) {
                    if let Some((mods, key)) = parse_key(seq) {
                        if ctx.input_mut(|i| i.consume_key(mods, key)) {
                            fired = Some(action.to_string()); break;
                        }
                    }
                }
            }
            if let Some(a) = fired { self.do_action(&a, ctx); }
        }

        // menu bar
        egui::TopBottomPanel::top("menu").frame(gap_frame(&pal, is_glass(&self.cfg.ui_style))).show(ctx, |ui| {
            card_frame(&pal, pal.panel_bg, is_glass(&self.cfg.ui_style)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("LEGEND TYPE").color(pal.accent).strong().size(15.0));
                ui.separator();
                ui.menu_button("File", |ui| {
                    if ui.button("New tab").clicked() { self.new_doc(); ui.close_menu(); }
                    if ui.button("Open...").clicked() { self.dialog = Dialog::Open; ui.close_menu(); }
                    let recent = self.cfg.recent.clone();
                    if !recent.is_empty() {
                        ui.menu_button("Open recent", |ui| {
                            for r in recent {
                                if ui.button(&r).clicked() { self.open_path(PathBuf::from(&r)); ui.close_menu(); }
                            }
                        });
                    }
                    ui.separator();
                    if ui.button("Save").clicked() { self.save_active(); ui.close_menu(); }
                    if ui.button("Save as...").clicked() { self.do_action("save_as", ctx); ui.close_menu(); }
                    if ui.button("Close tab").clicked() { self.do_action("close_tab", ctx); ui.close_menu(); }
                    ui.separator();
                    if ui.button("Settings...").clicked() { self.dialog = Dialog::Settings; ui.close_menu(); }
                    if ui.button("Update from GitHub").clicked() { self.update_from_github(); ui.close_menu(); }
                    if ui.button("Quit").clicked() { self.do_action("quit", ctx); ui.close_menu(); }
                });
                ui.menu_button("Edit", |ui| {
                    if ui.button("Find...").clicked() { self.dialog = Dialog::Find; ui.close_menu(); }
                    if ui.button("Replace...").clicked() { self.dialog = Dialog::Replace; ui.close_menu(); }
                    if ui.button("Go to line...").clicked() { self.dialog = Dialog::Goto; ui.close_menu(); }
                    if ui.button("Toggle comment").clicked() { self.toggle_comment(); ui.close_menu(); }
                    if ui.button("Duplicate line").clicked() { self.duplicate_line(); ui.close_menu(); }
                });
                ui.menu_button("Run", |ui| {
                    if ui.button("Run").clicked() { self.run_active(); ui.close_menu(); }
                    if ui.button("Stop").clicked() { self.stop_child(); ui.close_menu(); }
                    if ui.button("Toggle output pane").clicked() { self.do_action("output_toggle", ctx); ui.close_menu(); }
                });
                ui.menu_button("View", |ui| {
                    if ui.button("Zoom in").clicked() { self.do_action("zoom_in", ctx); ui.close_menu(); }
                    if ui.button("Zoom out").clicked() { self.do_action("zoom_out", ctx); ui.close_menu(); }
                    ui.separator();
                    for name in THEME_NAMES {
                        if ui.button(format!("Theme: {name}")).clicked() {
                            self.cfg.theme = name.into(); self.cfg.custom.clear(); self.cfg.save(); ui.close_menu();
                        }
                    }
                });
                ui.separator();
                // tabs
                let titles: Vec<String> = self.docs.iter().map(|d| d.title()).collect();
                let mut clicked = None; let mut close = None;
                for (i, title) in titles.iter().enumerate() {
                    let label = RichText::new(title).size(14.5).color(if i == self.active { pal.accent } else { pal.panel_fg });
                    let label = if i == self.active { label.strong() } else { label };
                    if ui.selectable_label(i == self.active, label).clicked() { clicked = Some(i); }
                    if ui.small_button("x").clicked() { close = Some(i); }
                }
                if ui.small_button("+").clicked() { self.new_doc(); }
                if let Some(i) = clicked { self.active = i; self.editor_focus_pending = true; }
                if let Some(i) = close {
                    if self.docs[i].dirty() { self.dialog = Dialog::ConfirmClose(i); }
                    else { self.close_doc(i); }
                }
            });
            });
        });

        // status bar
        egui::TopBottomPanel::bottom("status").frame(gap_frame(&pal, is_glass(&self.cfg.ui_style))).show(ctx, |ui| {
            card_frame(&pal, pal.panel_bg, is_glass(&self.cfg.ui_style)).show(ui, |ui| {
            let doc = &self.docs[self.active];
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("Ln {}, Col {}   {}   {}   font {:.0}   {}   v{}",
                    self.cursor_line, self.cursor_col, doc.lang(),
                    doc.path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "Untitled".into()),
                    self.cfg.font_size, self.cfg.theme, VERSION)).color(pal.panel_fg).size(12.0));
                if !self.status_msg.is_empty() {
                    ui.separator();
                    ui.label(RichText::new(&self.status_msg).color(pal.accent).size(12.0));
                }
            });
            });
        });

        // output pane
        if self.cfg.show_output {
            egui::TopBottomPanel::bottom("output")
                .resizable(true).default_height(self.cfg.output_height)
                .frame(gap_frame(&pal, is_glass(&self.cfg.ui_style)))
                .show(ctx, |ui| {
                    card_frame(&pal, pal.panel_bg, is_glass(&self.cfg.ui_style)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Output  (F5 / Ctrl+R run | Shift+F5 stop)").color(pal.panel_fg).size(12.0));
                        if ui.small_button("Clear").clicked() { self.output.clear(); }
                        if ui.small_button("Hide").clicked() { self.cfg.show_output = false; self.cfg.save(); }
                    });
                    egui::ScrollArea::vertical().stick_to_bottom(true).show(ui, |ui| {
                        ui.add(egui::Label::new(RichText::new(&self.output)
                            .font(FontId::monospace(self.cfg.font_size - 1.0)).color(pal.panel_fg))
                            .selectable(true));
                    });
                    });
                });
        }

        // editor
        egui::CentralPanel::default().frame(gap_frame(&pal, is_glass(&self.cfg.ui_style))).show(ctx, |ui| {
            card_frame(&pal, pal.bg, is_glass(&self.cfg.ui_style)).show(ui, |ui| {
            let size = self.cfg.font_size;
            let lang = self.docs[self.active].lang();
            let wrap = self.cfg.word_wrap;
            let avail = ui.available_width();
            egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    // Reserve gutter space; the numbers themselves are painted
                    // after the TextEdit runs, from its galley rows, so they
                    // can never stop partway or drift from the text.
                    let lines = self.docs[self.active].text.matches('\n').count() + 1;
                    let gutter_w = if self.cfg.line_numbers {
                        let digits = lines.to_string().len().max(2) as f32;
                        digits * size * 0.62 + 14.0
                    } else { 0.0 };
                    let gutter_rect = if self.cfg.line_numbers {
                        let (rect, _) = ui.allocate_exact_size(
                            egui::vec2(gutter_w, lines as f32 * size * 1.35),
                            egui::Sense::hover());
                        Some(rect)
                    } else { None };
                    let pal2 = pal.clone();
                    let mut layouter = |ui: &egui::Ui, text: &str, wrap_width: f32| {
                        let w = if wrap { wrap_width } else { f32::INFINITY };
                        ui.fonts(|f| f.layout_job(highlight_job(text, lang, &pal2, size, w)))
                    };
                    let doc = &mut self.docs[self.active];
                    let edit = egui::TextEdit::multiline(&mut doc.text)
                        .frame(false)
                        .font(FontId::monospace(size))
                        .text_color(pal.fg)
                        .desired_width(if wrap { (avail - gutter_w - 16.0).max(80.0) } else { f32::INFINITY })
                        .desired_rows(40)
                        .lock_focus(true)
                        .layouter(&mut layouter);
                    let out = edit.show(ui);
                    if let Some(grect) = gutter_rect {
                        let painter = ui.painter();
                        let ends: Vec<bool> = out.galley.rows.iter()
                            .map(|r| r.ends_with_newline).collect();
                        for (row_idx, line_no) in line_number_rows(&ends) {
                            let y = out.galley_pos.y + out.galley.rows[row_idx].rect.top();
                            painter.text(
                                egui::pos2(grect.right() - 6.0, y),
                                egui::Align2::RIGHT_TOP,
                                line_no.to_string(),
                                FontId::monospace(size),
                                pal.gutter_fg);
                        }
                        painter.line_segment(
                            [egui::pos2(grect.right() + 3.0, out.galley_pos.y),
                             egui::pos2(grect.right() + 3.0,
                                 out.galley_pos.y + out.galley.rect.height())],
                            egui::Stroke::new(1.0_f32, pal.gutter_fg));
                    }
                    let resp = out.response;
                    if let Some(state) = egui::TextEdit::load_state(ctx, resp.id) {
                        if let Some(range) = state.cursor.char_range() {
                            let upto: String = doc.text.chars().take(range.primary.index).collect();
                            self.cursor_line = upto.matches('\n').count() + 1;
                            self.cursor_col = upto.rsplit('\n').next().map(|s| s.chars().count()).unwrap_or(0) + 1;
                        }
                    }
                    // Only grab focus on launch / tab change / open / close.
                    // Requesting it every frame steals focus back from the
                    // terminal, AI box, dialogs and every other text field.
                    if self.editor_focus_pending {
                        resp.request_focus();
                        self.editor_focus_pending = false;
                    }
                });
            });
            });
        });

        self.show_dialogs(ctx, &pal);
    }
}

impl App {
    fn show_dialogs(&mut self, ctx: &egui::Context, pal: &Palette) {
        match self.dialog {
            Dialog::None => {}
            Dialog::Open | Dialog::SaveAs => {
                let save = matches!(self.dialog, Dialog::SaveAs);
                let mut open = true; let mut chosen: Option<PathBuf> = None; let mut cancel = false;
                egui::Window::new(if save { "Save as" } else { "Open file" })
                    .open(&mut open).resizable(true).default_size([560.0, 420.0])
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            if ui.button("^ Up").clicked() {
                                if let Some(p) = self.chooser_dir.parent() { self.chooser_dir = p.to_path_buf(); }
                            }
                            if ui.button("Home").clicked() {
                                self.chooser_dir = PathBuf::from(std::env::var("HOME").unwrap_or_default());
                            }
                            ui.label(self.chooser_dir.display().to_string());
                        });
                        ui.separator();
                        let mut entries: Vec<(bool, String, PathBuf)> = Vec::new();
                        if let Ok(rd) = std::fs::read_dir(&self.chooser_dir) {
                            for e in rd.flatten() {
                                let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
                                entries.push((is_dir, e.file_name().to_string_lossy().to_string(), e.path()));
                            }
                        }
                        entries.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.to_lowercase().cmp(&b.1.to_lowercase())));
                        egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                            for (is_dir, name, path) in entries {
                                if name.starts_with('.') && !is_dir { continue; }
                                let label = if is_dir { format!("[dir] {name}") } else { format!("   {name}") };
                                if ui.selectable_label(false, label).clicked() {
                                    if is_dir { self.chooser_dir = path; }
                                    else if save { self.chooser_name = name; }
                                    else { chosen = Some(path); }
                                }
                            }
                        });
                        if save {
                            ui.horizontal(|ui| {
                                ui.label("File name:");
                                ui.text_edit_singleline(&mut self.chooser_name);
                                if ui.button("Save").clicked() && !self.chooser_name.trim().is_empty() {
                                    chosen = Some(self.chooser_dir.join(self.chooser_name.trim()));
                                }
                            });
                        }
                        if ui.button("Cancel").clicked() { cancel = true; }
                    });
                if !open || cancel { self.dialog = Dialog::None; }
                if let Some(path) = chosen {
                    self.dialog = Dialog::None;
                    if save { let idx = self.active; self.write_doc(idx, path); }
                    else { self.open_path(path); }
                }
            }
            Dialog::Find | Dialog::Replace => {
                let replace = matches!(self.dialog, Dialog::Replace);
                let mut open = true;
                egui::Window::new(if replace { "Replace" } else { "Find" }).open(&mut open)
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| { ui.label("Find:"); ui.text_edit_singleline(&mut self.find_text); });
                        if replace {
                            ui.horizontal(|ui| { ui.label("Replace:"); ui.text_edit_singleline(&mut self.replace_text); });
                        }
                        ui.horizontal(|ui| {
                            if ui.button("Count matches").clicked() {
                                let n = if self.find_text.is_empty() { 0 }
                                    else { self.docs[self.active].text.matches(&self.find_text).count() };
                                self.find_msg = format!("{n} match(es)");
                            }
                            if replace && ui.button("Replace all").clicked() && !self.find_text.is_empty() {
                                let doc = &mut self.docs[self.active];
                                let n = doc.text.matches(&self.find_text).count();
                                doc.text = doc.text.replace(&self.find_text, &self.replace_text);
                                self.find_msg = format!("Replaced {n}");
                            }
                        });
                        ui.label(RichText::new(&self.find_msg).color(pal.accent));
                    });
                if !open { self.dialog = Dialog::None; }
            }
            Dialog::Goto => {
                let mut open = true; let mut go = false;
                egui::Window::new("Go to line").open(&mut open).show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Line:");
                        let r = ui.text_edit_singleline(&mut self.goto_text);
                        if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) { go = true; }
                        if ui.button("Go").clicked() { go = true; }
                    });
                });
                if go {
                    if let Ok(n) = self.goto_text.trim().parse::<usize>() {
                        self.cursor_line = n.max(1);
                        self.status_msg = format!("Line {n} (scroll to it - cursor tracking is approximate)");
                    }
                    self.dialog = Dialog::None;
                }
                if !open { self.dialog = Dialog::None; }
            }
            Dialog::ConfirmClose(idx) => {
                let mut open = true;
                egui::Window::new("Unsaved changes").open(&mut open).show(ctx, |ui| {
                    ui.label(format!("Save changes to {}?", self.docs.get(idx).map(|d| d.title()).unwrap_or_default()));
                    ui.horizontal(|ui| {
                        if ui.button("Save").clicked() {
                            self.active = idx;
                            if self.save_active() { self.close_doc(idx); }
                            self.dialog = Dialog::None;
                        }
                        if ui.button("Don't save").clicked() { self.close_doc(idx); self.dialog = Dialog::None; }
                        if ui.button("Cancel").clicked() { self.dialog = Dialog::None; }
                    });
                });
                if !open { self.dialog = Dialog::None; }
            }
            Dialog::ConfirmQuit => {
                let mut open = true;
                egui::Window::new("Unsaved changes").open(&mut open).show(ctx, |ui| {
                    ui.label("Some tabs have unsaved changes. Quit anyway?");
                    ui.horizontal(|ui| {
                        if ui.button("Quit anyway").clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        if ui.button("Cancel").clicked() { self.dialog = Dialog::None; }
                    });
                });
                if !open { self.dialog = Dialog::None; }
            }
            Dialog::Settings => self.settings_window(ctx, pal),
        }
    }

    fn settings_window(&mut self, ctx: &egui::Context, pal: &Palette) {
        let mut open = true;
        let mut changed = false;
        egui::Window::new("Legend Type - Settings").open(&mut open)
            .resizable(true).default_size([640.0, 560.0]).show(ctx, |ui| {
            ui.horizontal(|ui| {
                for (i, name) in ["Editor", "Colours", "Keybindings", "Run commands"].iter().enumerate() {
                    if ui.selectable_label(self.settings_tab == i, *name).clicked() { self.settings_tab = i; }
                }
            });
            ui.separator();
            egui::ScrollArea::vertical().show(ui, |ui| {
                match self.settings_tab {
                    0 => {
                        egui::Grid::new("editor_grid").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                            ui.label("Theme");
                            egui::ComboBox::from_id_salt("theme").selected_text(&self.cfg.theme).show_ui(ui, |ui| {
                                for name in THEME_NAMES {
                                    if ui.selectable_value(&mut self.cfg.theme, name.to_string(), name).changed() {
                                        self.cfg.custom.clear(); changed = true;
                                    }
                                }
                            });
                            ui.end_row();
                            ui.label("Style");
                            egui::ComboBox::from_id_salt("ui_style")
                                .selected_text(ui_style_label(&self.cfg.ui_style)).show_ui(ui, |ui| {
                                for (value, label) in UI_STYLES {
                                    if ui.selectable_value(&mut self.cfg.ui_style, value.to_string(), label).changed() {
                                        changed = true;
                                    }
                                }
                            });
                            ui.end_row();
                            ui.label("Font size");
                            if ui.add(egui::Slider::new(&mut self.cfg.font_size, 7.0..=40.0).step_by(1.0)).changed() { changed = true; }
                            ui.end_row();
                            ui.label("Font file (.ttf, blank = auto)");
                            if ui.text_edit_singleline(&mut self.cfg.font_file).changed() { changed = true; }
                            ui.end_row();
                            ui.label("Tab width");
                            if ui.add(egui::DragValue::new(&mut self.cfg.tab_width).range(1..=16)).changed() { changed = true; }
                            ui.end_row();
                            ui.label("Output pane height");
                            if ui.add(egui::Slider::new(&mut self.cfg.output_height, 60.0..=500.0)).changed() { changed = true; }
                            ui.end_row();
                        });
                        for (label, field) in [
                            ("Indent with spaces", &mut self.cfg.indent_spaces),
                            ("Line numbers", &mut self.cfg.line_numbers),
                            ("Word wrap", &mut self.cfg.word_wrap),
                            ("Auto-indent", &mut self.cfg.auto_indent),
                            ("Show output pane", &mut self.cfg.show_output),
                        ] {
                            if ui.checkbox(field, label).changed() { changed = true; }
                        }
                        ui.label(RichText::new("Font file change applies next launch. Everything else is live.")
                            .color(pal.gutter_fg).size(12.0));
                    }
                    1 => {
                        ui.label("Click a colour to change it. Saved on top of the theme.");
                        egui::Grid::new("colours").num_columns(4).spacing([10.0, 6.0]).show(ui, |ui| {
                            for (i, k) in COLOUR_KEYS.iter().enumerate() {
                                ui.label(*k);
                                let mut rgb = [pal.get(k).r(), pal.get(k).g(), pal.get(k).b()];
                                if ui.color_edit_button_srgb(&mut rgb).changed() {
                                    self.cfg.custom.insert(k.to_string(),
                                        to_hex(Color32::from_rgb(rgb[0], rgb[1], rgb[2])));
                                    changed = true;
                                }
                                if i % 2 == 1 { ui.end_row(); }
                            }
                        });
                        if ui.button("Reset colours to theme").clicked() {
                            self.cfg.custom.clear(); changed = true;
                        }
                    }
                    2 => {
                        ui.label("Click a binding, then press the new keys. Esc cancels.");
                        // capture
                        if let Some(action) = self.capturing.clone() {
                            let events = ctx.input(|i| i.events.clone());
                            for ev in events {
                                if let egui::Event::Key { key, pressed: true, modifiers, .. } = ev {
                                    if key == Key::Escape {
                                        self.capturing = None;
                                    } else if !matches!(key, Key::Tab) || modifiers.ctrl {
                                        let mut parts = Vec::new();
                                        if modifiers.ctrl { parts.push("ctrl".to_string()); }
                                        if modifiers.alt { parts.push("alt".to_string()); }
                                        if modifiers.shift { parts.push("shift".to_string()); }
                                        parts.push(key_name(key));
                                        self.cfg.keys.insert(action.clone(), parts.join("+"));
                                        self.capturing = None; changed = true;
                                    }
                                }
                            }
                        }
                        egui::Grid::new("keys").num_columns(2).spacing([12.0, 5.0]).show(ui, |ui| {
                            for (action, label, _) in ACTIONS {
                                ui.label(label);
                                let current = self.cfg.keys.get(action).cloned().unwrap_or_default();
                                let text = if self.capturing.as_deref() == Some(action) {
                                    "press keys...".to_string()
                                } else { current };
                                if ui.button(text).clicked() { self.capturing = Some(action.to_string()); }
                                ui.end_row();
                            }
                        });
                        if ui.button("Reset all keybindings").clicked() {
                            self.cfg.keys = ACTIONS.iter().map(|(a,_,d)| (a.to_string(), d.to_string())).collect();
                            changed = true;
                        }
                    }
                    _ => {
                        ui.label("Override how a language runs. Placeholders: {file} {dir} {name}. Blank = built-in.");
                        egui::Grid::new("runs").num_columns(2).spacing([12.0, 5.0]).show(ui, |ui| {
                            for lang in ALL_LANGS {
                                ui.label(lang);
                                let entry = self.cfg.run_commands.entry(lang.to_string()).or_default();
                                if ui.text_edit_singleline(entry).changed() { changed = true; }
                                ui.end_row();
                            }
                        });
                    }
                }
            });
        });
        if changed { self.cfg.save(); }
        if !open { self.dialog = Dialog::None; self.capturing = None; }
    }
}

fn main() -> eframe::Result {
    let files: Vec<String> = std::env::args().skip(1).collect();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1150.0, 780.0])
            .with_title("Legend Type"),
        ..Default::default()
    };
    eframe::run_native("Legend Type", options,
        Box::new(move |cc| Ok(Box::new(App::new(cc, files)))))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn modern_style_no_shadows_layered() {
        let pal = theme_palette("Legend Dark");
        // layers are distinct: base below card below raised, border visible
        assert_ne!(pal.base(), pal.panel_bg);
        assert_ne!(pal.raised(), pal.panel_bg);
        assert_ne!(pal.border(), pal.panel_bg);
        let ctx = egui::Context::default();
        apply_ui_style(&ctx, &pal, false);
        let s = ctx.style();
        assert_eq!(s.visuals.window_shadow, egui::Shadow::NONE);
        assert_eq!(s.visuals.popup_shadow, egui::Shadow::NONE);
        assert!(s.visuals.window_rounding.nw >= 10.0);
        assert_eq!(s.visuals.panel_fill, Color32::TRANSPARENT);
    }
    #[test]
    fn liquid_glass_style_is_translucent_and_optional() {
        // modern layered stays the default
        assert_eq!(Config::default().ui_style, "modern");
        assert!(!is_glass("modern"));
        assert!(is_glass("glass"));
        assert_eq!(ui_style_label("glass"), "Liquid glass");
        let pal = theme_palette("Legend Dark");
        // glass cards are translucent with bigger rounding; modern opaque
        let glass_card = card_frame(&pal, pal.panel_bg, true);
        assert!(glass_card.fill.a() < 255, "glass card must be translucent");
        assert!(glass_card.rounding.nw > card_frame(&pal, pal.panel_bg, false).rounding.nw);
        assert_eq!(card_frame(&pal, pal.panel_bg, false).fill.a(), 255);
        assert_eq!(gap_frame(&pal, true).fill, Color32::TRANSPARENT);
        assert_eq!(gap_frame(&pal, false).fill, Color32::TRANSPARENT);
        let ctx = egui::Context::default();
        apply_ui_style(&ctx, &pal, true);
        let s = ctx.style();
        assert!(s.visuals.window_fill.a() < 255, "glass windows translucent");
        assert!(s.visuals.window_rounding.nw >= 18.0);
        assert_ne!(s.visuals.window_shadow, egui::Shadow::NONE);
    }
    #[test]
    fn ui_source_is_ascii_no_tofu_glyphs() {
        // UI icons/labels must stay ASCII: the default egui/terminal fonts
        // lack many symbol glyphs, which showed up as tofu boxes.
        assert!(include_str!("main.rs").is_ascii(),
            "non-ASCII glyph in source may render as a tofu box");
    }
    #[test]
    fn keys_parse() {
        assert!(parse_key("ctrl+s").is_some());
        assert!(parse_key("ctrl+x").is_some());
        assert!(parse_key("ctrl+q").is_some());
        assert!(parse_key("ctrl+r").is_some());
        assert!(parse_key("ctrl+o").is_some());
        assert!(parse_key("ctrl+u").is_some());
        assert!(parse_key("f5").is_some());
        assert!(parse_key("ctrl+shift+s").is_some());
    }
    #[test]
    fn langs_and_run() {
        assert_eq!(language_for(Some(Path::new("a.py"))), "Python");
        assert_eq!(language_for(Some(Path::new("a.rs"))), "Rust");
        assert_eq!(language_for(Some(Path::new("a.html"))), "HTML");
        let argv = run_argv(Path::new("/tmp/a.py"), &HashMap::new()).unwrap();
        assert_eq!(argv[0], "python3");
        assert!(run_argv(Path::new("/tmp/a.md"), &HashMap::new()).is_err());
    }

    #[test]
    fn gutter_rows_cover_all_lines() {
        // 40 plain lines: every row numbered 1..=40 (the old Label gutter
        // stopped at 32 in the user's screenshot).
        let ends: Vec<bool> = (0..40).map(|i| i < 39).collect();
        let rows = line_number_rows(&ends);
        assert_eq!(rows.len(), 40);
        assert_eq!(rows[32], (32, 33));
        assert_eq!(rows[39], (39, 40));
        // Wrapped line: rows 0-1 are line 1, row 2 is line 2, row 3 blank line 3.
        let ends = vec![false, true, true, false];
        assert_eq!(line_number_rows(&ends), vec![(0, 1), (2, 2), (3, 3)]);
        // Trailing newline gives a final empty numbered line.
        let ends = vec![true, false];
        assert_eq!(line_number_rows(&ends), vec![(0, 1), (1, 2)]);
    }
    #[test]
    fn highlight_sections() {
        let pal = theme_palette("Legend Dark");
        let job = highlight_job("def f(): return 'hi' # c", "Python", &pal, 14.0, f32::INFINITY);
        assert!(job.sections.len() > 3);
        assert_eq!(job.text, "def f(): return 'hi' # c");
    }
}
