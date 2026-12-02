//! A person's own identity: the name in block letters, a short line under it, a picture and the
//! colors (ADR 0017). Studio, the node and the web client all draw from this one definition, so
//! changing it in one place changes it everywhere.
//!
//! Only pure rules live here (what a name may be, how it is drawn, which colors a theme has), so the
//! same code builds for the desktop and for WebAssembly. Reading and writing files is the product's.

use serde::{Deserialize, Serialize};

pub const DEFAULT_NAME: &str = "CHXCHX";
pub const DEFAULT_TAGLINE: &str = "control plane local para proyectos con agentes de IA";
/// The accent of the ChxStudio brand, when the person has not picked another.
pub const DEFAULT_ACCENT: &str = "#00d9ff";
/// Longest name that still reads on a phone once drawn in block letters.
pub const MAX_NAME: usize = 12;
pub const MAX_TAGLINE: usize = 64;
/// Rows of every block-letter glyph.
pub const GLYPH_ROWS: usize = 6;

/// What the person chose. The picture is a file next to this; `avatar_rev` says it exists and
/// changes whenever it is replaced, so a client never shows a stale one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Identity {
    pub name: String,
    pub tagline: String,
    /// `"studio"` (the default): the web client wears the theme chosen in Studio. `"auto"`: it follows
    /// the device (light or dark) instead.
    pub web_theme: String,
    pub avatar_rev: Option<u64>,
    /// Optional presentation name for the desktop assistant.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub white_label: Option<String>,
}

impl Default for Identity {
    fn default() -> Self {
        Self {
            name: DEFAULT_NAME.to_owned(),
            tagline: DEFAULT_TAGLINE.to_owned(),
            web_theme: "studio".to_owned(),
            avatar_rev: None,
            white_label: None,
        }
    }
}

/// What the node tells the web client, ready to draw.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdentityView {
    pub name: String,
    pub tagline: String,
    /// The name in block letters, one string per row.
    pub wordmark: Vec<String>,
    /// The accent, `#rrggbb`.
    pub accent: String,
    /// The second color of the gradient (the one chosen, or the one derived from the accent).
    pub accent2: String,
    pub avatar_rev: Option<u64>,
    /// Changes whenever anything the web client draws changes (name, line, picture, colors or
    /// theme), so a phone left open can tell it is out of date with one small request.
    #[serde(default)]
    pub revision: String,
}

impl Identity {
    /// The same identity with anything invalid put back to its default, and the name upper case.
    pub fn sanitized(&self) -> Self {
        Self {
            name: normalize_name(&self.name).unwrap_or_else(|_| DEFAULT_NAME.to_owned()),
            tagline: normalize_tagline(&self.tagline)
                .unwrap_or_else(|_| DEFAULT_TAGLINE.to_owned()),
            web_theme: if self.web_theme == "auto" {
                "auto".to_owned()
            } else {
                "studio".to_owned()
            },
            avatar_rev: self.avatar_rev,
            white_label: self
                .white_label
                .as_deref()
                .and_then(|name| normalize_white_label(name).ok()),
        }
    }

    pub fn view(&self, accent: Option<&str>, accent2: Option<&str>) -> IdentityView {
        let clean = self.sanitized();
        let accent = accent
            .and_then(normalize_accent)
            .unwrap_or_else(|| DEFAULT_ACCENT.to_owned());
        let (_, accent2) = gradient(&accent, accent2);
        IdentityView {
            wordmark: wordmark(&clean.name),
            name: clean.name,
            tagline: clean.tagline,
            accent,
            accent2,
            avatar_rev: clean.avatar_rev,
            revision: String::new(),
        }
    }
}

/// Keeps the chosen spelling for plain text labels in Studio.
pub fn normalize_white_label(input: &str) -> Result<String, String> {
    let name = input.trim();
    if name.is_empty() || name.chars().count() > 40 || name.chars().any(char::is_control) {
        return Err("Escribe un nombre de 1 a 40 caracteres, en una sola línea.".into());
    }
    Ok(name.to_owned())
}

/// Upper case, letters, digits, spaces, `-` and `.`; between 1 and [`MAX_NAME`] characters.
pub fn normalize_name(input: &str) -> Result<String, String> {
    let name: String = input
        .trim()
        .chars()
        .flat_map(char::to_uppercase)
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if name.is_empty() {
        return Err("El nombre no puede estar vacío".to_owned());
    }
    if name.chars().count() > MAX_NAME {
        return Err(format!("El nombre admite hasta {MAX_NAME} caracteres"));
    }
    if let Some(bad) = name.chars().find(|c| glyph(*c).is_none()) {
        return Err(format!(
            "«{bad}» no se puede dibujar: usa letras sin tilde, números, espacio, «-» o «.»"
        ));
    }
    Ok(name)
}

/// A short line, no control characters. Empty means "the default one".
pub fn normalize_tagline(input: &str) -> Result<String, String> {
    let line = input.trim();
    if line.is_empty() {
        return Ok(DEFAULT_TAGLINE.to_owned());
    }
    if line.chars().count() > MAX_TAGLINE {
        return Err(format!("El lema admite hasta {MAX_TAGLINE} caracteres"));
    }
    if line.chars().any(char::is_control) {
        return Err("El lema no puede llevar saltos de línea ni caracteres de control".to_owned());
    }
    Ok(line.to_owned())
}

/// `#RRGGBB` (any case, with or without the `#`) as lower-case `#rrggbb`.
pub fn normalize_accent(input: &str) -> Option<String> {
    let hex = input.trim().trim_start_matches('#');
    (hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()))
        .then(|| format!("#{}", hex.to_ascii_lowercase()))
}

// ---- block letters ---------------------------------------------------------------------------

const SPACE: [&str; GLYPH_ROWS] = ["   ", "   ", "   ", "   ", "   ", "   "];

/// The font: six rows per character, drawn with block and double-line characters.
const GLYPHS: &[(char, [&str; GLYPH_ROWS])] = &[
    (
        'A',
        [
            " █████╗ ",
            "██╔══██╗",
            "███████║",
            "██╔══██║",
            "██║  ██║",
            "╚═╝  ╚═╝",
        ],
    ),
    (
        'B',
        [
            "██████╗ ",
            "██╔══██╗",
            "██████╔╝",
            "██╔══██╗",
            "██████╔╝",
            "╚═════╝ ",
        ],
    ),
    (
        'C',
        [
            " ██████╗",
            "██╔════╝",
            "██║     ",
            "██║     ",
            "╚██████╗",
            " ╚═════╝",
        ],
    ),
    (
        'D',
        [
            "██████╗ ",
            "██╔══██╗",
            "██║  ██║",
            "██║  ██║",
            "██████╔╝",
            "╚═════╝ ",
        ],
    ),
    (
        'E',
        [
            "███████╗",
            "██╔════╝",
            "█████╗  ",
            "██╔══╝  ",
            "███████╗",
            "╚══════╝",
        ],
    ),
    (
        'F',
        [
            "███████╗",
            "██╔════╝",
            "█████╗  ",
            "██╔══╝  ",
            "██║     ",
            "╚═╝     ",
        ],
    ),
    (
        'G',
        [
            " ██████╗ ",
            "██╔════╝ ",
            "██║  ███╗",
            "██║   ██║",
            "╚██████╔╝",
            " ╚═════╝ ",
        ],
    ),
    (
        'H',
        [
            "██╗  ██╗",
            "██║  ██║",
            "███████║",
            "██╔══██║",
            "██║  ██║",
            "╚═╝  ╚═╝",
        ],
    ),
    ('I', ["██╗", "██║", "██║", "██║", "██║", "╚═╝"]),
    (
        'J',
        [
            "     ██╗",
            "     ██║",
            "     ██║",
            "██   ██║",
            "╚█████╔╝",
            " ╚════╝ ",
        ],
    ),
    (
        'K',
        [
            "██╗  ██╗",
            "██║ ██╔╝",
            "█████╔╝ ",
            "██╔═██╗ ",
            "██║  ██╗",
            "╚═╝  ╚═╝",
        ],
    ),
    (
        'L',
        [
            "██╗     ",
            "██║     ",
            "██║     ",
            "██║     ",
            "███████╗",
            "╚══════╝",
        ],
    ),
    (
        'M',
        [
            "███╗   ███╗",
            "████╗ ████║",
            "██╔████╔██║",
            "██║╚██╔╝██║",
            "██║ ╚═╝ ██║",
            "╚═╝     ╚═╝",
        ],
    ),
    (
        'N',
        [
            "███╗   ██╗",
            "████╗  ██║",
            "██╔██╗ ██║",
            "██║╚██╗██║",
            "██║ ╚████║",
            "╚═╝  ╚═══╝",
        ],
    ),
    (
        'O',
        [
            " ██████╗ ",
            "██╔═══██╗",
            "██║   ██║",
            "██║   ██║",
            "╚██████╔╝",
            " ╚═════╝ ",
        ],
    ),
    (
        'P',
        [
            "██████╗ ",
            "██╔══██╗",
            "██████╔╝",
            "██╔═══╝ ",
            "██║     ",
            "╚═╝     ",
        ],
    ),
    (
        'Q',
        [
            " ██████╗ ",
            "██╔═══██╗",
            "██║   ██║",
            "██║▄▄ ██║",
            "╚██████╔╝",
            " ╚══▀▀═╝ ",
        ],
    ),
    (
        'R',
        [
            "██████╗ ",
            "██╔══██╗",
            "██████╔╝",
            "██╔══██╗",
            "██║  ██║",
            "╚═╝  ╚═╝",
        ],
    ),
    (
        'S',
        [
            "███████╗",
            "██╔════╝",
            "███████╗",
            "╚════██║",
            "███████║",
            "╚══════╝",
        ],
    ),
    (
        'T',
        [
            "████████╗",
            "╚══██╔══╝",
            "   ██║   ",
            "   ██║   ",
            "   ██║   ",
            "   ╚═╝   ",
        ],
    ),
    (
        'U',
        [
            "██╗   ██╗",
            "██║   ██║",
            "██║   ██║",
            "██║   ██║",
            "╚██████╔╝",
            " ╚═════╝ ",
        ],
    ),
    (
        'V',
        [
            "██╗   ██╗",
            "██║   ██║",
            "██║   ██║",
            "╚██╗ ██╔╝",
            " ╚████╔╝ ",
            "  ╚═══╝  ",
        ],
    ),
    (
        'W',
        [
            "██╗    ██╗",
            "██║    ██║",
            "██║ █╗ ██║",
            "██║███╗██║",
            "╚███╔███╔╝",
            " ╚══╝╚══╝ ",
        ],
    ),
    (
        'X',
        [
            "██╗  ██╗",
            "╚██╗██╔╝",
            " ╚███╔╝ ",
            " ██╔██╗ ",
            "██╔╝ ██╗",
            "╚═╝  ╚═╝",
        ],
    ),
    (
        'Y',
        [
            "██╗   ██╗",
            "╚██╗ ██╔╝",
            " ╚████╔╝ ",
            "  ╚██╔╝  ",
            "   ██║   ",
            "   ╚═╝   ",
        ],
    ),
    (
        'Z',
        [
            "███████╗",
            "╚══███╔╝",
            "  ███╔╝ ",
            " ███╔╝  ",
            "███████╗",
            "╚══════╝",
        ],
    ),
    (
        '0',
        [
            " ██████╗ ",
            "██╔═████╗",
            "██║██╔██║",
            "████╔╝██║",
            "╚██████╔╝",
            " ╚═════╝ ",
        ],
    ),
    ('1', [" ██╗", "███║", "╚██║", " ██║", " ██║", " ╚═╝"]),
    (
        '2',
        [
            "██████╗ ",
            "╚════██╗",
            " █████╔╝",
            "██╔═══╝ ",
            "███████╗",
            "╚══════╝",
        ],
    ),
    (
        '3',
        [
            "██████╗ ",
            "╚════██╗",
            " █████╔╝",
            " ╚═══██╗",
            "██████╔╝",
            "╚═════╝ ",
        ],
    ),
    (
        '4',
        [
            "██╗  ██╗",
            "██║  ██║",
            "███████║",
            "╚════██║",
            "     ██║",
            "     ╚═╝",
        ],
    ),
    (
        '5',
        [
            "███████╗",
            "██╔════╝",
            "███████╗",
            "╚════██║",
            "███████║",
            "╚══════╝",
        ],
    ),
    (
        '6',
        [
            " ██████╗ ",
            "██╔════╝ ",
            "███████╗ ",
            "██╔═══██╗",
            "╚██████╔╝",
            " ╚═════╝ ",
        ],
    ),
    (
        '7',
        [
            "███████╗",
            "╚════██║",
            "    ██╔╝",
            "   ██╔╝ ",
            "   ██║  ",
            "   ╚═╝  ",
        ],
    ),
    (
        '8',
        [
            " █████╗ ",
            "██╔══██╗",
            "╚█████╔╝",
            "██╔══██╗",
            "╚█████╔╝",
            " ╚════╝ ",
        ],
    ),
    (
        '9',
        [
            " █████╗ ",
            "██╔══██╗",
            "╚██████║",
            " ╚═══██║",
            " █████╔╝",
            " ╚════╝ ",
        ],
    ),
    (
        '-',
        [
            "        ",
            "        ",
            "█████╗  ",
            "╚════╝  ",
            "        ",
            "        ",
        ],
    ),
    ('.', ["   ", "   ", "   ", "   ", "██╗", "╚═╝"]),
];

fn glyph(c: char) -> Option<&'static [&'static str; GLYPH_ROWS]> {
    if c == ' ' {
        return Some(&SPACE);
    }
    GLYPHS
        .iter()
        .find(|(wanted, _)| *wanted == c)
        .map(|(_, rows)| rows)
}

/// The name drawn in block letters: [`GLYPH_ROWS`] strings of the same width. A character that
/// cannot be drawn is left out (names are validated before this).
pub fn wordmark(name: &str) -> Vec<String> {
    let mut rows = vec![String::new(); GLYPH_ROWS];
    for c in name.chars().flat_map(char::to_uppercase) {
        let Some(glyph) = glyph(c) else { continue };
        let width = glyph
            .iter()
            .map(|row| row.chars().count())
            .max()
            .unwrap_or(0);
        for (row, text) in rows.iter_mut().zip(glyph) {
            row.push_str(text);
            for _ in text.chars().count()..width {
                row.push(' ');
            }
        }
    }
    rows
}

// ---- colors ------------------------------------------------------------------------------------

/// `#rrggbb` as three bytes.
pub fn rgb(hex: &str) -> Option<(u8, u8, u8)> {
    let hex = normalize_accent(hex)?;
    let value = u32::from_str_radix(&hex[1..], 16).ok()?;
    Some(((value >> 16) as u8, (value >> 8) as u8, value as u8))
}

fn to_hex((r, g, b): (u8, u8, u8)) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn mix(a: (u8, u8, u8), b: (u8, u8, u8), toward_b: f32) -> (u8, u8, u8) {
    let blend =
        |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * toward_b).round() as u8;
    (blend(a.0, b.0), blend(a.1, b.1), blend(a.2, b.2))
}

/// The two colors of the brand gradient: the accent on top and the second color at the bottom. When
/// the person chose no second color it is the accent a little toward blue, so with the default cyan
/// this is the cyan-to-blue of the terminal banner.
pub fn gradient(accent: &str, accent2: Option<&str>) -> (String, String) {
    let top = rgb(accent)
        .or_else(|| rgb(DEFAULT_ACCENT))
        .unwrap_or((0, 217, 255));
    let bottom = accent2
        .and_then(rgb)
        .unwrap_or_else(|| mix(top, (0x2a, 0x4b, 0xff), 0.55));
    (to_hex(top), to_hex(bottom))
}

/// Two-color gradients ready to pick: `(id, name, accent, second color)`.
pub const COLOR_PAIRS: &[(&str, &str, &str, &str)] = &[
    ("neon", "Neón", "#22d3ff", "#2a6bff"),
    ("aurora", "Aurora", "#34d399", "#22d3ff"),
    ("ocean", "Océano", "#4c9aff", "#a78bfa"),
    ("violet", "Violeta", "#a78bfa", "#f472b6"),
    ("sunset", "Atardecer", "#fb923c", "#f472b6"),
    ("fire", "Fuego", "#fbbf24", "#f2707a"),
    ("mint", "Menta", "#5eead4", "#34d399"),
];

/// A preset of [`COLOR_PAIRS`] by id.
pub fn color_pair(id: &str) -> Option<(&'static str, &'static str)> {
    COLOR_PAIRS
        .iter()
        .find(|pair| pair.0 == id)
        .map(|pair| (pair.2, pair.3))
}

/// A theme of the web client, with the colors of the Studio theme of the same id.
#[derive(Clone, Copy, Debug)]
pub struct WebTheme {
    pub id: &'static str,
    pub name: &'static str,
    pub dark: bool,
    pub bg: u32,
    pub panel: u32,
    pub panel2: u32,
    pub line: u32,
    pub text: u32,
    pub muted: u32,
    pub accent: u32,
    pub ok: u32,
    pub warn: u32,
    pub bad: u32,
}

const fn theme(
    id: &'static str,
    name: &'static str,
    dark: bool,
    [bg, panel, panel2, line, text, muted, accent, ok, warn, bad]: [u32; 10],
) -> WebTheme {
    WebTheme {
        id,
        name,
        dark,
        bg,
        panel,
        panel2,
        line,
        text,
        muted,
        accent,
        ok,
        warn,
        bad,
    }
}

/// Same ids as the themes of Studio; a test in the product keeps the shared colors equal.
pub const WEB_THEMES: &[WebTheme] = &[
    theme(
        "chxchx",
        "ChxStudio Oscuro",
        true,
        [
            0x070B14, 0x0D1524, 0x121C2E, 0x1C2940, 0xE6EDF7, 0x8FA1BC, 0x22D3FF, 0x3DD68C,
            0xF5B84B, 0xF2707A,
        ],
    ),
    theme(
        "midnight",
        "Medianoche",
        true,
        [
            0x000000, 0x0A0C12, 0x10131B, 0x161A24, 0xE8ECF4, 0x8A93A6, 0x22D3FF, 0x3DD68C,
            0xF5B84B, 0xF2707A,
        ],
    ),
    theme(
        "graphite",
        "Grafito",
        true,
        [
            0x181818, 0x252526, 0x2D2D30, 0x333333, 0xD8D8D8, 0x9A9A9A, 0x4FC1FF, 0x3DD68C,
            0xF5B84B, 0xF2707A,
        ],
    ),
    theme(
        "forest",
        "Bosque",
        true,
        [
            0x08110E, 0x101C18, 0x16261F, 0x1B2E26, 0xE4F2EC, 0x8DAB9E, 0x5EEAD4, 0x3DD68C,
            0xF5B84B, 0xF2707A,
        ],
    ),
    theme(
        "light",
        "Claro",
        false,
        [
            0xF7F9FC, 0xFFFFFF, 0xEEF2F7, 0xDCE3EE, 0x16202F, 0x4F5F78, 0x0A7EA4, 0x168A54,
            0xB26B00, 0xC93642,
        ],
    ),
    theme(
        "contrast",
        "Alto contraste",
        true,
        [
            0x000000, 0x050505, 0x0F0F0F, 0x6B6B6B, 0xFFFFFF, 0xE0E0E0, 0xFFD400, 0x4DFF9A,
            0xFFD400, 0xFF6B6B,
        ],
    ),
];

pub fn web_theme(id: &str) -> Option<&'static WebTheme> {
    WEB_THEMES.iter().find(|theme| theme.id == id)
}

fn css_hex(value: u32) -> String {
    format!("#{value:06x}")
}

/// The CSS that makes the web client look like the person's choice, served before the app starts so
/// nothing flashes. `studio_theme` is `Some(id)` when the client must use a Studio theme (otherwise
/// it follows the device); `accent` replaces the highlight in both cases.
pub fn theme_css(
    studio_theme: Option<&str>,
    accent: Option<&str>,
    accent2: Option<&str>,
) -> String {
    let theme = studio_theme.and_then(web_theme);
    let accent = accent
        .and_then(normalize_accent)
        .or_else(|| theme.map(|theme| css_hex(theme.accent)));
    let mut css = String::new();
    if let Some(theme) = theme {
        css.push_str(&format!(
            ":root {{ color-scheme: {scheme}; --bg: {}; --panel: {}; --panel2: {}; --line: {}; --text: {}; --muted: {}; --ok: {}; --warn: {}; --bad: {}; --shadow: {shadow}; }}\n",
            css_hex(theme.bg),
            css_hex(theme.panel),
            css_hex(theme.panel2),
            css_hex(theme.line),
            css_hex(theme.text),
            css_hex(theme.muted),
            css_hex(theme.ok),
            css_hex(theme.warn),
            css_hex(theme.bad),
            scheme = if theme.dark { "dark" } else { "light" },
            shadow = if theme.dark {
                "0 1px 2px rgba(0, 0, 0, 0.35), 0 6px 18px rgba(0, 0, 0, 0.28)"
            } else {
                "0 1px 2px rgba(18, 24, 33, 0.05), 0 6px 18px rgba(18, 24, 33, 0.07)"
            },
        ));
    }
    if let Some(accent) = accent {
        let (top, bottom) = gradient(&accent, accent2);
        let (r, g, b) = rgb(&accent).unwrap_or((0, 217, 255));
        // Dark text on a bright accent, light text on a dark one.
        let luminance = 0.299 * f32::from(r) + 0.587 * f32::from(g) + 0.114 * f32::from(b);
        let ink = if luminance > 150.0 {
            "#00131a"
        } else {
            "#ffffff"
        };
        css.push_str(&format!(
            ":root {{ --accent: {accent}; --accent2: {bottom}; --accent-ink: {ink}; --brand: linear-gradient(135deg, {top} 0%, {bottom} 100%); --glow: 0 0 22px rgba({r}, {g}, {b}, 0.18); }}\n"
        ));
    }
    css
}

// ---- the banner as a picture ------------------------------------------------------------------------

/// One character cell of the drawing and the thickness of its strokes.
const CELL_W: i32 = 20;
const CELL_H: i32 = 40;
const STROKE: i32 = 5;
const OFFSET: i32 = 6;

/// Rectangles, collected as SVG.
#[derive(Default)]
struct Canvas {
    shapes: String,
}

impl Canvas {
    fn rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        self.shapes.push_str(&format!(
            "<rect x=\"{x0}\" y=\"{y0}\" width=\"{}\" height=\"{}\"/>",
            x1 - x0,
            y1 - y0
        ));
    }

    /// A stroke along the row `y`, from `x0` to `x1`.
    fn across(&mut self, x0: i32, x1: i32, y: i32) {
        self.rect(x0, y - STROKE / 2, x1, y + STROKE / 2 + 1);
    }

    /// A stroke down the column `x`, from `y0` to `y1`.
    fn down(&mut self, x: i32, y0: i32, y1: i32) {
        self.rect(x - STROKE / 2, y0, x + STROKE / 2 + 1, y1);
    }
}

/// The block letters as an SVG: no font needed, so it looks the same on every device. Only box
/// characters are ever drawn (the text of the name never reaches the SVG), so it holds no markup of
/// the person's.
pub fn banner_svg(rows: &[String], top: &str, bottom: &str, label: &str) -> String {
    // The label is the name, already validated; anything else is dropped so it can never close the attribute.
    let label: String = label
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '.'))
        .collect();
    let (top, bottom) = gradient(top, Some(bottom));
    let cols = rows
        .iter()
        .map(|row| row.chars().count())
        .max()
        .unwrap_or(0) as i32;
    let (width, height) = (cols * CELL_W, rows.len() as i32 * CELL_H);
    let mut canvas = Canvas::default();
    let half = STROKE / 2;
    let d = OFFSET;
    for (row, line) in rows.iter().enumerate() {
        for (col, ch) in line.chars().enumerate() {
            let (l, t) = (col as i32 * CELL_W, row as i32 * CELL_H);
            let (r, b) = (l + CELL_W, t + CELL_H);
            let (cx, cy) = (l + CELL_W / 2, t + CELL_H / 2);
            match ch {
                '█' => canvas.rect(l, t, r, b),
                '▄' => canvas.rect(l, cy, r, b),
                '▀' => canvas.rect(l, t, r, cy),
                '═' => {
                    canvas.across(l, r, cy - d);
                    canvas.across(l, r, cy + d);
                }
                '║' => {
                    canvas.down(cx - d, t, b);
                    canvas.down(cx + d, t, b);
                }
                '╔' => {
                    canvas.down(cx - d, cy - d - half, b);
                    canvas.across(cx - d - half, r, cy - d);
                    canvas.down(cx + d, cy + d - half, b);
                    canvas.across(cx + d - half, r, cy + d);
                }
                '╗' => {
                    canvas.down(cx + d, cy - d - half, b);
                    canvas.across(l, cx + d + half + 1, cy - d);
                    canvas.down(cx - d, cy + d - half, b);
                    canvas.across(l, cx - d + half + 1, cy + d);
                }
                '╚' => {
                    canvas.down(cx - d, t, cy + d + half + 1);
                    canvas.across(cx - d - half, r, cy + d);
                    canvas.down(cx + d, t, cy - d + half + 1);
                    canvas.across(cx + d - half, r, cy - d);
                }
                '╝' => {
                    canvas.down(cx + d, t, cy + d + half + 1);
                    canvas.across(l, cx + d + half + 1, cy + d);
                    canvas.down(cx - d, t, cy - d + half + 1);
                    canvas.across(l, cx - d + half + 1, cy - d);
                }
                _ => {}
            }
        }
    }
    let shapes = canvas.shapes;
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"-12 -12 {} {}\" role=\"img\" aria-label=\"{label}\">\
<defs><linearGradient id=\"g\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"{height}\" gradientUnits=\"userSpaceOnUse\">\
<stop offset=\"0\" stop-color=\"{top}\"/><stop offset=\"1\" stop-color=\"{bottom}\"/></linearGradient>\
<filter id=\"b\" x=\"-10%\" y=\"-20%\" width=\"120%\" height=\"140%\"><feGaussianBlur stdDeviation=\"7\"/></filter></defs>\
<g fill=\"url(#g)\" filter=\"url(#b)\" opacity=\"0.55\">{shapes}</g><g fill=\"url(#g)\" shape-rendering=\"crispEdges\">{shapes}</g></svg>",
        width + 24,
        height + 24,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_glyph_is_six_rows_of_one_width() {
        for (c, rows) in GLYPHS {
            let width = rows[0].chars().count();
            assert!(width >= 3, "{c}");
            for row in rows {
                assert_eq!(row.chars().count(), width, "{c}: {row:?}");
            }
        }
    }

    /// To look at the font: `cargo test -p chxchx-protocol show_every_glyph -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn show_every_glyph() {
        for group in ["ABCDEFGHIJKLM", "NOPQRSTUVWXYZ", "0123456789-."] {
            for row in wordmark(group) {
                println!("{row}");
            }
            println!();
        }
    }

    #[test]
    fn every_letter_and_digit_has_a_glyph() {
        for c in ('A'..='Z').chain('0'..='9') {
            assert!(glyph(c).is_some(), "{c}");
        }
        assert!(glyph('-').is_some() && glyph('.').is_some() && glyph(' ').is_some());
    }

    #[test]
    fn the_default_name_draws_the_banner_of_the_terminal() {
        let rows = wordmark(DEFAULT_NAME);
        assert_eq!(rows.len(), GLYPH_ROWS);
        assert_eq!(rows[0], " ██████╗██╗  ██╗██╗  ██╗ ██████╗██╗  ██╗██╗  ██╗");
        assert_eq!(rows[5], " ╚═════╝╚═╝  ╚═╝╚═╝  ╚═╝ ╚═════╝╚═╝  ╚═╝╚═╝  ╚═╝");
        let width = rows[0].chars().count();
        assert!(
            rows.iter().all(|row| row.chars().count() == width),
            "a clean rectangle"
        );
    }

    #[test]
    fn a_name_is_upper_cased_trimmed_and_limited() {
        assert_eq!(
            normalize_name("  ana  pérez ".replace('é', "e").as_str()).unwrap(),
            "ANA PEREZ"
        );
        assert_eq!(normalize_name("dev-01").unwrap(), "DEV-01");
        assert!(normalize_name("").is_err());
        assert!(normalize_name("   ").is_err());
        assert!(normalize_name("DEMASIADOS CARACTERES").is_err());
        assert!(
            normalize_name("ñandú")
                .unwrap_err()
                .contains("no se puede dibujar")
        );
        assert!(normalize_name("<b>").is_err(), "markup never gets through");
    }

    #[test]
    fn a_wide_name_still_draws_every_character() {
        let rows = wordmark(&normalize_name("MMMMMMMMMMMM").unwrap());
        assert!(rows[0].chars().count() >= 12 * 11);
    }

    #[test]
    fn the_tagline_falls_back_and_refuses_control_characters() {
        assert_eq!(normalize_tagline("   ").unwrap(), DEFAULT_TAGLINE);
        assert_eq!(normalize_tagline(" hola ").unwrap(), "hola");
        assert!(normalize_tagline("uno\ndos").is_err());
        assert!(normalize_tagline(&"x".repeat(MAX_TAGLINE + 1)).is_err());
    }

    #[test]
    fn an_accent_is_read_in_any_case_with_or_without_the_hash() {
        assert_eq!(normalize_accent("#00D9FF").as_deref(), Some("#00d9ff"));
        assert_eq!(normalize_accent("00d9ff").as_deref(), Some("#00d9ff"));
        assert_eq!(normalize_accent("#00d9f"), None);
        assert_eq!(normalize_accent("#zzzzzz"), None);
        assert_eq!(rgb("#ff8000"), Some((255, 128, 0)));
    }

    #[test]
    fn the_default_gradient_is_the_cyan_to_blue_of_the_brand() {
        let (top, bottom) = gradient(DEFAULT_ACCENT, None);
        assert_eq!(top, "#00d9ff");
        assert_eq!(bottom, "#178bff");
        let (_, pink_bottom) = gradient("#f472b6", None);
        assert_ne!(pink_bottom, bottom, "another accent, another gradient");
        // A second color of their own replaces the derived one; a bad one is ignored.
        assert_eq!(
            gradient("#f472b6", Some("#22d3ff")),
            ("#f472b6".to_owned(), "#22d3ff".to_owned())
        );
        assert_eq!(gradient("#f472b6", Some("rojo")).1, pink_bottom);
    }

    #[test]
    fn invalid_things_in_a_saved_identity_become_defaults_instead_of_breaking_the_screen() {
        let broken = Identity {
            name: "ñ<script>".to_owned(),
            tagline: "a\u{7}b".to_owned(),
            web_theme: "rojo".to_owned(),
            avatar_rev: Some(3),
            white_label: None,
        };
        let clean = broken.sanitized();
        assert_eq!(clean.name, DEFAULT_NAME);
        assert_eq!(clean.tagline, DEFAULT_TAGLINE);
        assert_eq!(
            clean.web_theme, "studio",
            "an unknown mode is the default one"
        );
        assert_eq!(clean.avatar_rev, Some(3));
        let view = broken.view(Some("rojo"), Some("azul"));
        assert_eq!(view.accent, DEFAULT_ACCENT);
        assert_eq!(view.wordmark.len(), GLYPH_ROWS);
    }

    #[test]
    fn the_css_follows_the_device_unless_a_studio_theme_is_asked_for() {
        assert_eq!(
            theme_css(None, None, None),
            "",
            "nothing chosen: the app's own look"
        );
        let accent_only = theme_css(None, Some("#f472b6"), None);
        assert!(accent_only.contains("--accent: #f472b6") && !accent_only.contains("--bg"));
        let themed = theme_css(Some("light"), None, None);
        assert!(themed.contains("color-scheme: light") && themed.contains("--bg: #f7f9fc"));
        assert!(
            themed.contains("--accent: #0a7ea4"),
            "the theme's own highlight"
        );
        let both = theme_css(Some("graphite"), Some("#ff0000"), None);
        assert!(
            both.contains("--accent: #ff0000"),
            "the person's accent wins: {both}"
        );
        assert_eq!(theme_css(Some("nope"), None, None), "");
    }

    #[test]
    fn a_bright_accent_gets_dark_ink_and_a_dark_one_light_ink() {
        assert!(theme_css(None, Some("#ffd400"), None).contains("--accent-ink: #00131a"));
        assert!(theme_css(None, Some("#1a2a8c"), None).contains("--accent-ink: #ffffff"));
    }

    #[test]
    fn the_svg_draws_only_shapes_and_never_the_text_of_the_name() {
        let svg = banner_svg(&wordmark("ana"), DEFAULT_ACCENT, "#178bff", "ANA");
        assert!(svg.starts_with("<svg") && svg.ends_with("</svg>"));
        assert!(
            svg.contains("aria-label=\"ANA\""),
            "the name is its accessible text"
        );
        let hostile = banner_svg(
            &wordmark("ana"),
            DEFAULT_ACCENT,
            "#178bff",
            "\"><script>x</script>",
        );
        assert!(!hostile.contains("<script"), "no tag survives");
        assert!(
            hostile.contains("aria-label=\"scriptxscript\""),
            "only harmless characters remain"
        );
        assert!(svg.contains("<rect") && svg.contains("linearGradient"));
        assert!(
            !svg.contains("<text"),
            "no text in the picture: only shapes"
        );
        assert!(!svg.contains("script"));
    }

    #[test]
    fn the_web_client_wears_the_theme_of_studio_unless_the_person_asks_it_to_follow_the_device() {
        assert_eq!(Identity::default().web_theme, "studio");
        let device = Identity {
            web_theme: "auto".into(),
            ..Identity::default()
        };
        assert_eq!(device.sanitized().web_theme, "auto");
    }

    #[test]
    fn a_second_color_reaches_the_gradient_the_glow_and_the_view() {
        let css = theme_css(None, Some("#fb923c"), Some("#f472b6"));
        assert!(
            css.contains("--accent: #fb923c") && css.contains("--accent2: #f472b6"),
            "{css}"
        );
        assert!(
            css.contains("linear-gradient(135deg, #fb923c 0%, #f472b6 100%)"),
            "{css}"
        );
        let view = Identity::default().view(Some("#fb923c"), Some("#f472b6"));
        assert_eq!(
            (view.accent.as_str(), view.accent2.as_str()),
            ("#fb923c", "#f472b6")
        );
        // Without one, the derived color is what the picture and the page both use.
        let plain = Identity::default().view(Some("#fb923c"), None);
        assert_eq!(plain.accent2, gradient("#fb923c", None).1);
        assert!(
            theme_css(None, Some("#fb923c"), None)
                .contains(&format!("--accent2: {}", plain.accent2))
        );
    }

    #[test]
    fn a_theme_sets_the_shadow_for_its_kind_of_background() {
        assert!(theme_css(Some("chxchx"), None, None).contains("rgba(0, 0, 0, 0.35)"));
        assert!(theme_css(Some("light"), None, None).contains("rgba(18, 24, 33, 0.05)"));
    }

    #[test]
    fn every_ready_made_gradient_is_valid_and_has_its_own_id() {
        let mut ids: Vec<_> = COLOR_PAIRS.iter().map(|pair| pair.0).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), COLOR_PAIRS.len());
        for (id, name, a, b) in COLOR_PAIRS {
            assert!(
                rgb(a).is_some() && rgb(b).is_some() && !name.is_empty(),
                "{id}"
            );
            assert_ne!(a, b, "{id}: two different colors");
            assert_eq!(color_pair(id), Some((*a, *b)));
        }
        assert_eq!(color_pair("nope"), None);
    }

    #[test]
    fn every_web_theme_has_a_distinct_id_and_readable_text() {
        let mut ids: Vec<_> = WEB_THEMES.iter().map(|theme| theme.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), WEB_THEMES.len());
        for theme in WEB_THEMES {
            assert_ne!(theme.bg, theme.text, "{}", theme.id);
            assert_eq!(web_theme(theme.id).map(|t| t.name), Some(theme.name));
        }
    }
}
