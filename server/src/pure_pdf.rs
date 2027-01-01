//! Zero-dependency pure-Rust PDF 1.4 generator used automatically when the Typst CLI
//! is unavailable (in particular on Android, where SELinux/W^X blocks executing standalone
//! CLI binaries from app storage).
//!
//! Uses built-in PDF Type1 fonts (`Helvetica` / `Helvetica-Bold`) for fast, offline,
//! dependency-free generation of crisp A4 portrait/landscape reports and Sanction Orders.

use crate::models::{AppSettings, BillDetail, MultiSectionReportRequest, ReportPdfColumn, ReportPdfRequest};
use crate::rupees_to_words::{format_inr_compact, rupees_to_words};
use flate2::{write::ZlibEncoder, Compression};
use std::io::Write;
use std::sync::OnceLock;

const A4_PORTRAIT_W: f64 = 595.28;
const A4_PORTRAIT_H: f64 = 841.89;
const FOOTER_LOGO_BYTES: &[u8] = include_bytes!("../../templates/madgod_logo.png");

struct EmbeddedLogo {
    width: u32,
    height: u32,
    rgb_zlib: Vec<u8>,
    alpha_zlib: Vec<u8>,
}

fn load_footer_logo() -> Option<&'static EmbeddedLogo> {
    static LOGO: OnceLock<Option<EmbeddedLogo>> = OnceLock::new();
    LOGO.get_or_init(|| {
        let img = image::load_from_memory(FOOTER_LOGO_BYTES).ok()?.to_rgba8();
        let (width, height) = img.dimensions();
        if width == 0 || height == 0 {
            return None;
        }
        let pixels = img.as_raw();
        let mut rgb = Vec::with_capacity((width * height * 3) as usize);
        let mut alpha = Vec::with_capacity((width * height) as usize);
        for px in pixels.chunks_exact(4) {
            let a = px[3] as u16;
            let inv = 255u16 - a;
            // Pre-composite onto white so viewers that ignore /SMask still render cleanly.
            rgb.push(((px[0] as u16 * a + 255 * inv) / 255) as u8);
            rgb.push(((px[1] as u16 * a + 255 * inv) / 255) as u8);
            rgb.push(((px[2] as u16 * a + 255 * inv) / 255) as u8);
            alpha.push(px[3]);
        }
        let mut rgb_enc = ZlibEncoder::new(Vec::new(), Compression::default());
        rgb_enc.write_all(&rgb).ok()?;
        let rgb_zlib = rgb_enc.finish().ok()?;

        let mut alpha_enc = ZlibEncoder::new(Vec::new(), Compression::default());
        alpha_enc.write_all(&alpha).ok()?;
        let alpha_zlib = alpha_enc.finish().ok()?;

        Some(EmbeddedLogo {
            width,
            height,
            rgb_zlib,
            alpha_zlib,
        })
    })
    .as_ref()
}

#[derive(Clone, Copy)]
enum Font {
    Regular,
    Bold,
}

impl Font {
    fn key(self) -> &'static str {
        match self {
            Font::Regular => "/F1",
            Font::Bold => "/F2",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Align {
    Left,
    Center,
    Right,
}

impl Align {
    fn from_str(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "right" => Align::Right,
            "center" => Align::Center,
            _ => Align::Left,
        }
    }
}

/// Normalizes UTF-8 text (including Indian Rupee symbol and common punctuation) into safe
/// WinAnsi/ASCII bytes for PDF Type1 Helvetica strings, escaping `(`, `)`, and `\`.
fn sanitize_pdf_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '₹' => out.push_str("Rs."),
            '—' | '–' | '−' => out.push('-'),
            '‘' | '’' => out.push('\''),
            '“' | '”' => out.push('"'),
            '…' => out.push_str("..."),
            '•' => out.push('*'),
            '\u{00A0}' => out.push(' '),
            '\t' => out.push(' '),
            '\r' => {}
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            c if c.is_ascii() && (c >= ' ' || c == '\n') => out.push(c),
            c => {
                // Keep Latin-1 printable range as single bytes via latin1 fallback? No, emit clean '?'
                // for non-ASCII scripts so the PDF stream stays strictly valid.
                if (c as u32) <= 0xFF && c >= '\u{00A0}' {
                    out.push(' ');
                } else {
                    out.push('?');
                }
            }
        }
    }
    out
}

/// Approximate advance width for PDF Helvetica / Helvetica-Bold (good enough for tight wrapping).
fn char_width_factor(c: char, bold: bool) -> f64 {
    let base = match c {
        'i' | 'l' | '!' | '|' | '.' | ',' | ':' | ';' | '\'' | ' ' => 0.27,
        'f' | 'j' | 'r' | 't' | '(' | ')' | '[' | ']' | '-' | '/' => 0.34,
        'I' => 0.30,
        'm' | 'w' | 'M' | 'W' => 0.80,
        'A'..='Z' => 0.66,
        '0'..='9' => 0.56,
        'a'..='z' => 0.52,
        _ => 0.55,
    };
    if bold { base * 1.07 } else { base }
}

fn measure_text(text: &str, font_size: f64, font: Font) -> f64 {
    let bold = matches!(font, Font::Bold);
    let clean = text.replace('₹', "Rs.");
    clean.chars().map(|c| char_width_factor(c, bold) * font_size).sum()
}

fn wrap_text(text: &str, max_width: f64, font_size: f64, font: Font) -> Vec<String> {
    if max_width <= 8.0 {
        return vec![text.trim().to_string()];
    }
    let mut lines = Vec::new();
    for para in text.replace('\r', "").split('\n') {
        let trimmed = para.trim();
        if trimmed.is_empty() {
            if !lines.is_empty() {
                lines.push(String::new());
            }
            continue;
        }
        let mut current = String::new();
        for word in trimmed.split_whitespace() {
            if current.is_empty() {
                if measure_text(word, font_size, font) <= max_width {
                    current.push_str(word);
                } else {
                    // Break very long unbroken token (e.g. FTO/HOA number)
                    let mut chunk = String::new();
                    for ch in word.chars() {
                        chunk.push(ch);
                        if measure_text(&chunk, font_size, font) > max_width && chunk.len() > 1 {
                            chunk.pop();
                            lines.push(std::mem::take(&mut chunk));
                            chunk.push(ch);
                        }
                    }
                    current = chunk;
                }
            } else {
                let candidate = format!("{} {}", current, word);
                if measure_text(&candidate, font_size, font) <= max_width {
                    current = candidate;
                } else {
                    lines.push(std::mem::take(&mut current));
                    if measure_text(word, font_size, font) <= max_width {
                        current.push_str(word);
                    } else {
                        let mut chunk = String::new();
                        for ch in word.chars() {
                            chunk.push(ch);
                            if measure_text(&chunk, font_size, font) > max_width && chunk.len() > 1 {
                                chunk.pop();
                                lines.push(std::mem::take(&mut chunk));
                                chunk.push(ch);
                            }
                        }
                        current = chunk;
                    }
                }
            }
        }
        if !current.is_empty() {
            lines.push(current);
        }
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

#[derive(Clone, Copy)]
struct Rgb(f64, f64, f64);

const COL_INK_DARK: Rgb = Rgb(0.059, 0.090, 0.165);      // #0F172A
const COL_ROYAL_NAVY: Rgb = Rgb(0.118, 0.227, 0.541);    // #1E3A8A
const COL_INDIGO: Rgb = Rgb(0.263, 0.220, 0.792);        // #4338CA
const COL_VIOLET: Rgb = Rgb(0.486, 0.227, 0.929);        // #7C3AED
const COL_TEAL_DARK: Rgb = Rgb(0.059, 0.463, 0.431);     // #0F766E
const COL_CYAN: Rgb = Rgb(0.024, 0.714, 0.831);          // #06B6D4
const COL_CYAN_LIGHT: Rgb = Rgb(0.647, 0.953, 0.988);    // #A5F3FC
const COL_EMERALD: Rgb = Rgb(0.016, 0.471, 0.341);       // #047857
const COL_AMBER: Rgb = Rgb(0.706, 0.325, 0.035);         // #B45309
const COL_ROSE: Rgb = Rgb(0.745, 0.071, 0.235);          // #BE123C
const COL_SLATE_MUTED: Rgb = Rgb(0.278, 0.333, 0.412);   // #475569
const COL_SLATE_LIGHT: Rgb = Rgb(0.886, 0.910, 0.941);   // #E2E8F0
const COL_BORDER_SOFT: Rgb = Rgb(0.796, 0.835, 0.882);   // #CBD5E1
const COL_ZEBRA_TINT: Rgb = Rgb(0.973, 0.980, 0.988);    // #F8FAFC
const COL_TOTAL_TINT: Rgb = Rgb(0.933, 0.949, 1.000);    // #EEF2FF
const COL_WHITE: Rgb = Rgb(1.0, 1.0, 1.0);

struct PdfDoc {
    page_w: f64,
    page_h: f64,
    margin_x: f64,
    margin_top: f64,
    margin_bottom: f64,
    y: f64,
    pages: Vec<String>,
    current: String,
    footer_left: String,
    modern: bool,
}

impl PdfDoc {
    fn new(landscape: bool, footer_left: String, modern: bool) -> Self {
        let (page_w, page_h) = if landscape {
            (A4_PORTRAIT_H, A4_PORTRAIT_W)
        } else {
            (A4_PORTRAIT_W, A4_PORTRAIT_H)
        };
        let margin_x = 24.0;
        let margin_top = 26.0;
        let margin_bottom = 36.0;
        Self {
            page_w,
            page_h,
            margin_x,
            margin_top,
            margin_bottom,
            y: page_h - margin_top,
            pages: Vec::new(),
            current: String::new(),
            footer_left,
            modern,
        }
    }

    fn content_w(&self) -> f64 {
        self.page_w - 2.0 * self.margin_x
    }

    fn min_y(&self) -> f64 {
        self.margin_bottom
    }

    fn new_page(&mut self) {
        let finished = std::mem::take(&mut self.current);
        self.pages.push(finished);
        self.y = self.page_h - self.margin_top;
    }

    fn ensure_space(&mut self, height: f64) {
        if self.y - height < self.min_y() {
            self.new_page();
        }
    }

    fn draw_text_rgb(&mut self, x: f64, y: f64, size: f64, font: Font, color: Rgb, text: &str) {
        let escaped = sanitize_pdf_text(text).replace('\n', " ");
        self.current.push_str(&format!(
            "q {:.3} {:.3} {:.3} rg BT {} {:.2} Tf {:.2} {:.2} Td ({}) Tj ET Q\n",
            color.0,
            color.1,
            color.2,
            font.key(),
            size,
            x,
            y,
            escaped
        ));
    }

    fn draw_text(&mut self, x: f64, y: f64, size: f64, font: Font, text: &str) {
        let escaped = sanitize_pdf_text(text).replace('\n', " ");
        self.current.push_str(&format!(
            "BT {} {:.2} Tf {:.2} {:.2} Td ({}) Tj ET\n",
            font.key(),
            size,
            x,
            y,
            escaped
        ));
    }

    fn draw_text_aligned_rgb(
        &mut self,
        x: f64,
        w: f64,
        y: f64,
        size: f64,
        font: Font,
        align: Align,
        color: Rgb,
        text: &str,
    ) {
        let tw = measure_text(text, size, font);
        let draw_x = match align {
            Align::Left => x,
            Align::Center => x + ((w - tw) / 2.0).max(0.0),
            Align::Right => x + (w - tw).max(0.0),
        };
        self.draw_text_rgb(draw_x, y, size, font, color, text);
    }

    fn draw_text_aligned(
        &mut self,
        x: f64,
        w: f64,
        y: f64,
        size: f64,
        font: Font,
        align: Align,
        text: &str,
    ) {
        let tw = measure_text(text, size, font);
        let draw_x = match align {
            Align::Left => x,
            Align::Center => x + ((w - tw) / 2.0).max(0.0),
            Align::Right => x + (w - tw).max(0.0),
        };
        self.draw_text(draw_x, y, size, font, text);
    }

    fn draw_line(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, width: f64) {
        self.current.push_str(&format!(
            "{:.2} w {:.2} {:.2} m {:.2} {:.2} l S\n",
            width, x1, y1, x2, y2
        ));
    }

    fn draw_rect(&mut self, x: f64, y: f64, w: f64, h: f64, stroke_w: f64, fill_gray: Option<f64>) {
        if let Some(g) = fill_gray {
            self.current.push_str(&format!(
                "q {:.2} g {:.2} {:.2} {:.2} {:.2} re f Q\n",
                g, x, y, w, h
            ));
        }
        if stroke_w > 0.0 {
            self.current.push_str(&format!(
                "{:.2} w {:.2} {:.2} {:.2} {:.2} re S\n",
                stroke_w, x, y, w, h
            ));
        }
    }

    fn draw_rect_rgb(
        &mut self,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        stroke_w: f64,
        stroke_col: Option<Rgb>,
        fill_col: Option<Rgb>,
    ) {
        if let Some(f) = fill_col {
            self.current.push_str(&format!(
                "q {:.3} {:.3} {:.3} rg {:.2} {:.2} {:.2} {:.2} re f Q\n",
                f.0, f.1, f.2, x, y, w, h
            ));
        }
        if stroke_w > 0.0 {
            let s = stroke_col.unwrap_or(Rgb(0.0, 0.0, 0.0));
            self.current.push_str(&format!(
                "q {:.3} {:.3} {:.3} RG {:.2} w {:.2} {:.2} {:.2} {:.2} re S Q\n",
                s.0, s.1, s.2, stroke_w, x, y, w, h
            ));
        }
    }

    fn draw_modern_hero(&mut self, office_header: &str, title: &str, subtitle: &str) {
        let cw = self.content_w();
        let x0 = self.margin_x;
        let max_text_w = cw - 135.0;
        let office_upper = office_header.trim().to_ascii_uppercase();
        let office_lines = if !office_upper.is_empty() {
            wrap_text(&office_upper, max_text_w, 6.4, Font::Bold)
        } else {
            Vec::new()
        };
        let has_sub = !subtitle.trim().is_empty();
        let sub_lines = if has_sub {
            wrap_text(subtitle.trim(), max_text_w, 7.6, Font::Regular)
        } else {
            Vec::new()
        };
        let banner_h = 28.0
            + (office_lines.len() as f64) * 9.0
            + if !office_lines.is_empty() { 4.0 } else { 0.0 }
            + if has_sub { (sub_lines.len() as f64) * 10.0 + 4.0 } else { 0.0 };
        let top_y = self.y;
        let bot_y = top_y - banner_h;

        // Multi-band gradient-like backdrop (#0F172A -> #1E3A8A -> #0F766E)
        let bands = 10;
        let bw = cw / bands as f64;
        for b in 0..bands {
            let t = b as f64 / (bands - 1) as f64;
            let (r, g, bl) = if t < 0.55 {
                let u = t / 0.55;
                (
                    COL_INK_DARK.0 + (COL_ROYAL_NAVY.0 - COL_INK_DARK.0) * u,
                    COL_INK_DARK.1 + (COL_ROYAL_NAVY.1 - COL_INK_DARK.1) * u,
                    COL_INK_DARK.2 + (COL_ROYAL_NAVY.2 - COL_INK_DARK.2) * u,
                )
            } else {
                let u = (t - 0.55) / 0.45;
                (
                    COL_ROYAL_NAVY.0 + (COL_TEAL_DARK.0 - COL_ROYAL_NAVY.0) * u,
                    COL_ROYAL_NAVY.1 + (COL_TEAL_DARK.1 - COL_ROYAL_NAVY.1) * u,
                    COL_ROYAL_NAVY.2 + (COL_TEAL_DARK.2 - COL_ROYAL_NAVY.2) * u,
                )
            };
            self.draw_rect_rgb(x0 + b as f64 * bw, bot_y, bw + 0.5, banner_h, 0.0, None, Some(Rgb(r, g, bl)));
        }

        // Bottom rainbow accent stripe
        let s_w = cw / 3.0;
        self.draw_rect_rgb(x0, bot_y, s_w + 0.3, 2.8, 0.0, None, Some(COL_CYAN));
        self.draw_rect_rgb(x0 + s_w, bot_y, s_w + 0.3, 2.8, 0.0, None, Some(COL_VIOLET));
        self.draw_rect_rgb(x0 + 2.0 * s_w, bot_y, s_w, 2.8, 0.0, None, Some(COL_AMBER));

        // Right-side snapshot badge
        let badge_w = 104.0;
        let badge_h = 26.0;
        let bx = x0 + cw - badge_w - 10.0;
        let by = bot_y + (banner_h - badge_h) / 2.0;
        self.draw_rect_rgb(bx, by, badge_w, badge_h, 0.6, Some(COL_CYAN), Some(COL_INK_DARK));
        self.draw_text_aligned_rgb(bx, badge_w, by + 15.5, 5.8, Font::Bold, Align::Center, COL_CYAN_LIGHT, "REPORT DATE");
        let stamp = chrono::Local::now().format("%d/%m/%Y").to_string();
        self.draw_text_aligned_rgb(bx, badge_w, by + 6.5, 7.2, Font::Bold, Align::Center, COL_WHITE, &stamp);

        let mut ty = top_y - 10.0;
        if !office_lines.is_empty() {
            for line in &office_lines {
                self.draw_text_rgb(x0 + 12.0, ty, 6.4, Font::Bold, COL_CYAN_LIGHT, line);
                ty -= 9.0;
            }
            ty -= 4.0;
        } else {
            ty -= 2.0;
        }
        self.draw_text_rgb(x0 + 12.0, ty, 12.5, Font::Bold, COL_WHITE, title.trim());
        ty -= 11.0;
        for line in sub_lines {
            self.draw_text_rgb(x0 + 12.0, ty, 7.5, Font::Regular, COL_SLATE_LIGHT, &line);
            ty -= 9.5;
        }

        self.y = bot_y - 8.0;
    }

    fn draw_modern_kpis(&mut self, kpis: &[crate::models::ReportKpiItem]) {
        if kpis.is_empty() {
            return;
        }
        let palette = [COL_INDIGO, COL_EMERALD, COL_CYAN, COL_AMBER, COL_VIOLET, COL_ROSE];
        let gap = 6.0;
        let count = kpis.len();
        let card_w = (self.content_w() - gap * (count.saturating_sub(1) as f64)) / count as f64;
        let card_h = 34.0;
        self.ensure_space(card_h + 6.0);
        let bot_y = self.y - card_h;
        let mut x = self.margin_x;
        for (i, k) in kpis.iter().enumerate() {
            let accent = palette[i % palette.len()];
            self.draw_rect_rgb(x, bot_y, card_w, card_h, 0.55, Some(COL_BORDER_SOFT), Some(COL_WHITE));
            self.draw_rect_rgb(x, bot_y, 3.2, card_h, 0.0, None, Some(accent));
            self.draw_text_rgb(x + 7.0, bot_y + card_h - 10.0, 5.8, Font::Bold, COL_SLATE_MUTED, &k.label.to_ascii_uppercase());
            self.draw_text_rgb(x + 7.0, bot_y + card_h - 22.0, 9.2, Font::Bold, accent, &k.value);
            if !k.sub.trim().is_empty() {
                self.draw_text_rgb(x + 7.0, bot_y + 4.5, 5.6, Font::Regular, COL_SLATE_MUTED, k.sub.trim());
            }
            x += card_w + gap;
        }
        self.y = bot_y - 8.0;
    }

    fn draw_modern_section_header(&mut self, idx: usize, title: &str, subtitle: &str) {
        let accents = [COL_ROYAL_NAVY, COL_EMERALD, COL_VIOLET, COL_AMBER];
        let accent = accents[idx % accents.len()];
        let h = if subtitle.trim().is_empty() { 18.0 } else { 25.0 };
        self.ensure_space(h + 24.0);
        let bot_y = self.y - h;
        self.draw_rect_rgb(self.margin_x, bot_y, self.content_w(), h, 0.4, Some(COL_BORDER_SOFT), Some(COL_ZEBRA_TINT));
        self.draw_rect_rgb(self.margin_x, bot_y, 3.6, h, 0.0, None, Some(accent));
        self.draw_text_rgb(self.margin_x + 8.0, self.y - 11.5, 8.8, Font::Bold, accent, title);
        if !subtitle.trim().is_empty() {
            self.draw_text_rgb(self.margin_x + 8.0, bot_y + 4.5, 6.8, Font::Regular, COL_SLATE_MUTED, subtitle.trim());
        }
        self.y = bot_y - 4.0;
    }

    fn draw_paragraph(&mut self, text: &str, size: f64, font: Font, align: Align, line_gap: f64) {
        let lines = wrap_text(text, self.content_w(), size, font);
        let lh = size + line_gap;
        for line in lines {
            self.ensure_space(lh);
            self.y -= size;
            self.draw_text_aligned(self.margin_x, self.content_w(), self.y, size, font, align, &line);
            self.y -= line_gap;
        }
    }

    fn draw_table(
        &mut self,
        columns: &[ReportPdfColumn],
        rows: &[Vec<String>],
        totals: Option<&[String]>,
    ) {
        if columns.is_empty() {
            return;
        }
        let col_count = columns.len();
        let font_size = if col_count >= 13 {
            6.2
        } else if col_count >= 9 {
            7.0
        } else {
            8.0
        };
        let line_h = font_size + 2.2;
        let pad_x = 3.0;
        let pad_y = 3.2;

        let total_weight: f64 = columns
            .iter()
            .map(|c| if c.width > 0.1 { c.width } else { 1.0 })
            .sum();
        let col_widths: Vec<f64> = columns
            .iter()
            .map(|c| {
                let w = if c.width > 0.1 { c.width } else { 1.0 };
                (w / total_weight) * self.content_w()
            })
            .collect();

        let render_row = |doc: &mut PdfDoc,
                          cells: &[String],
                          font: Font,
                          row_kind: u8| {
            // row_kind: 0=body even, 1=body odd (zebra), 2=header, 3=total
            let wrapped: Vec<Vec<String>> = (0..col_count)
                .map(|i| {
                    let raw = cells.get(i).map(|s| s.as_str()).unwrap_or("");
                    wrap_text(raw, (col_widths[i] - 2.0 * pad_x).max(6.0), font_size, font)
                })
                .collect();
            let max_lines = wrapped.iter().map(|v| v.len()).max().unwrap_or(1).max(1);
            let row_h = (max_lines as f64) * line_h + 2.0 * pad_y;
            let top_y = doc.y;
            let bot_y = top_y - row_h;

            let mut x = doc.margin_x;
            for i in 0..col_count {
                let w = col_widths[i];
                let text_col = if doc.modern {
                    let (fill, stroke, sw, tc) = match row_kind {
                        2 => (Some(COL_ROYAL_NAVY), Some(COL_ROYAL_NAVY), 0.4, COL_WHITE),
                        3 => (Some(COL_TOTAL_TINT), Some(COL_ROYAL_NAVY), 0.55, COL_INK_DARK),
                        1 => (Some(COL_ZEBRA_TINT), Some(COL_BORDER_SOFT), 0.38, COL_INK_DARK),
                        _ => (Some(COL_WHITE), Some(COL_BORDER_SOFT), 0.38, COL_INK_DARK),
                    };
                    doc.draw_rect_rgb(x, bot_y, w, row_h, sw, stroke, fill);
                    tc
                } else {
                    let fill_g = match row_kind {
                        2 => Some(0.92),
                        3 => Some(0.94),
                        1 => Some(0.97),
                        _ => None,
                    };
                    doc.draw_rect(x, bot_y, w, row_h, 0.45, fill_g);
                    Rgb(0.0, 0.0, 0.0)
                };
                let align = Align::from_str(&columns[i].align);
                let mut text_y = top_y - pad_y - font_size;
                for line in &wrapped[i] {
                    if doc.modern {
                        doc.draw_text_aligned_rgb(
                            x + pad_x,
                            (w - 2.0 * pad_x).max(4.0),
                            text_y,
                            font_size,
                            font,
                            align,
                            text_col,
                            line,
                        );
                    } else {
                        doc.draw_text_aligned(
                            x + pad_x,
                            (w - 2.0 * pad_x).max(4.0),
                            text_y,
                            font_size,
                            font,
                            align,
                            line,
                        );
                    }
                    text_y -= line_h;
                }
                x += w;
            }
            doc.y = bot_y;
        };

        let header_labels: Vec<String> = columns.iter().map(|c| c.label.clone()).collect();
        let estimate_row_h = |cells: &[String], font: Font| -> f64 {
            let max_lines = (0..col_count)
                .map(|i| {
                    let raw = cells.get(i).map(|s| s.as_str()).unwrap_or("");
                    wrap_text(raw, (col_widths[i] - 2.0 * pad_x).max(6.0), font_size, font).len()
                })
                .max()
                .unwrap_or(1)
                .max(1);
            (max_lines as f64) * line_h + 2.0 * pad_y
        };

        let hdr_h = estimate_row_h(&header_labels, Font::Bold);
        if self.y - hdr_h < self.min_y() {
            self.new_page();
        }
        render_row(self, &header_labels, Font::Bold, 2);

        for (r_idx, row) in rows.iter().enumerate() {
            let rh = estimate_row_h(row, Font::Regular);
            if self.y - rh < self.min_y() {
                self.new_page();
                render_row(self, &header_labels, Font::Bold, 2);
            }
            render_row(self, row, Font::Regular, if r_idx % 2 == 1 { 1 } else { 0 });
        }

        if let Some(tot) = totals {
            if !tot.is_empty() {
                let th = estimate_row_h(tot, Font::Bold);
                if self.y - th < self.min_y() {
                    self.new_page();
                    render_row(self, &header_labels, Font::Bold, 2);
                }
                render_row(self, tot, Font::Bold, 3);
            }
        }
    }

    fn finish(mut self) -> Vec<u8> {
        let last = std::mem::take(&mut self.current);
        self.pages.push(last);
        let total_pages = self.pages.len();

        let logo = load_footer_logo();

        // Stamp footer onto every page
        let w = self.page_w;
        let mx = self.margin_x;
        let cw = w - 2.0 * mx;
        let footer_left = self.footer_left;
        let modern = self.modern;
        for (idx, content) in self.pages.iter_mut().enumerate() {
            let line_y = 25.0;
            let text_y = 12.0;
            if modern {
                let seg = cw / 4.0;
                for (si, col) in [COL_CYAN, COL_INDIGO, COL_VIOLET, COL_EMERALD].iter().enumerate() {
                    content.push_str(&format!(
                        "q {:.3} {:.3} {:.3} rg {:.2} {:.2} {:.2} 1.80 re f Q\n",
                        col.0,
                        col.1,
                        col.2,
                        mx + si as f64 * seg,
                        line_y,
                        seg + 0.3
                    ));
                }
            } else {
                content.push_str(&format!(
                    "0.40 w {:.2} {:.2} m {:.2} {:.2} l S\n",
                    mx, line_y, w - mx, line_y
                ));
            }
            let text_x = if let Some(l) = logo {
                let logo_h = 12.0;
                let logo_w = logo_h * (l.width as f64 / l.height as f64);
                let logo_y = 9.0;
                content.push_str(&format!(
                    "q {:.2} 0 0 {:.2} {:.2} {:.2} cm /Im1 Do Q\n",
                    logo_w, logo_h, mx, logo_y
                ));
                mx + logo_w + 6.0
            } else {
                mx
            };
            let left_safe = sanitize_pdf_text(&footer_left);
            if modern {
                content.push_str(&format!(
                    "q {:.3} {:.3} {:.3} rg BT /F1 7.00 Tf {:.2} {:.2} Td ({}) Tj ET Q\n",
                    COL_SLATE_MUTED.0, COL_SLATE_MUTED.1, COL_SLATE_MUTED.2, text_x, text_y, left_safe
                ));
                let right_str = format!("Page {} of {}", idx + 1, total_pages);
                let rw = measure_text(&right_str, 7.0, Font::Bold);
                let pill_w = rw + 12.0;
                let pill_h = 13.0;
                let px = w - mx - pill_w;
                let py = 8.5;
                content.push_str(&format!(
                    "q {:.3} {:.3} {:.3} rg {:.2} {:.2} {:.2} {:.2} re f Q\n",
                    COL_ROYAL_NAVY.0, COL_ROYAL_NAVY.1, COL_ROYAL_NAVY.2, px, py, pill_w, pill_h
                ));
                content.push_str(&format!(
                    "q 1.000 1.000 1.000 rg BT /F2 7.00 Tf {:.2} {:.2} Td ({}) Tj ET Q\n",
                    px + 6.0,
                    py + 4.0,
                    right_str
                ));
            } else {
                content.push_str(&format!(
                    "BT /F1 7.20 Tf {:.2} {:.2} Td ({}) Tj ET\n",
                    text_x, text_y, left_safe
                ));
                let right_str = format!("Page {} of {}", idx + 1, total_pages);
                let rw = measure_text(&right_str, 7.5, Font::Regular);
                content.push_str(&format!(
                    "BT /F1 7.50 Tf {:.2} {:.2} Td ({}) Tj ET\n",
                    w - mx - rw,
                    text_y,
                    right_str
                ));
            }
        }

        // Assemble minimal valid PDF 1.4 binary with accurate xref table
        // Objects:
        // 1: Catalog
        // 2: Pages
        // 3: Font /F1 (Helvetica)
        // 4: Font /F2 (Helvetica-Bold)
        // Optional when logo is present:
        // 5: Image /Im1 (DeviceRGB, FlateDecode, /SMask 6 0 R)
        // 6: Soft-mask image (DeviceGray, FlateDecode)
        // For each page i: page_obj = first_page_obj + 2*i, content_obj = first_page_obj + 2*i + 1
        let has_logo = logo.is_some();
        let first_page_obj = if has_logo { 7 } else { 5 };
        let mut objects: Vec<Vec<u8>> = Vec::with_capacity((first_page_obj - 1) + total_pages * 2);
        let kids: String = (0..total_pages)
            .map(|i| format!("{} 0 R", first_page_obj + i * 2))
            .collect::<Vec<_>>()
            .join(" ");

        objects.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
        objects.push(format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids, total_pages).into_bytes());
        objects.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec());
        objects.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>".to_vec());

        if let Some(l) = logo {
            let mut img_obj = format!(
                "<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode /SMask 6 0 R /Length {} >>\nstream\n",
                l.width,
                l.height,
                l.rgb_zlib.len()
            )
            .into_bytes();
            img_obj.extend_from_slice(&l.rgb_zlib);
            img_obj.extend_from_slice(b"\nendstream");
            objects.push(img_obj);

            let mut mask_obj = format!(
                "<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /FlateDecode /Length {} >>\nstream\n",
                l.width,
                l.height,
                l.alpha_zlib.len()
            )
            .into_bytes();
            mask_obj.extend_from_slice(&l.alpha_zlib);
            mask_obj.extend_from_slice(b"\nendstream");
            objects.push(mask_obj);
        }

        let resources = if has_logo {
            "<< /Font << /F1 3 0 R /F2 4 0 R >> /XObject << /Im1 5 0 R >> >>"
        } else {
            "<< /Font << /F1 3 0 R /F2 4 0 R >> >>"
        };

        for (i, stream_str) in self.pages.iter().enumerate() {
            let content_obj_num = first_page_obj + i * 2 + 1;
            let page_dict = format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.2} {:.2}] /Resources {} /Contents {} 0 R >>",
                self.page_w, self.page_h, resources, content_obj_num
            );
            objects.push(page_dict.into_bytes());

            let stream_bytes = stream_str.as_bytes();
            let mut content_obj = format!("<< /Length {} >>\nstream\n", stream_bytes.len()).into_bytes();
            content_obj.extend_from_slice(stream_bytes);
            content_obj.extend_from_slice(b"endstream");
            objects.push(content_obj);
        }

        let mut pdf = Vec::with_capacity(8192);
        pdf.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");
        let mut offsets = Vec::with_capacity(objects.len() + 1);
        offsets.push(0usize);

        for (idx, body) in objects.iter().enumerate() {
            offsets.push(pdf.len());
            pdf.extend_from_slice(format!("{} 0 obj\n", idx + 1).as_bytes());
            pdf.extend_from_slice(body);
            pdf.extend_from_slice(b"\nendobj\n");
        }

        let xref_offset = pdf.len();
        pdf.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
        pdf.extend_from_slice(b"0000000000 65535 f \n");
        for off in &offsets[1..] {
            pdf.extend_from_slice(format!("{:010} 00000 n \n", off).as_bytes());
        }
        pdf.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n",
                objects.len() + 1,
                xref_offset
            )
            .as_bytes(),
        );
        pdf
    }
}

pub fn render_report_pdf(req: &ReportPdfRequest, settings: &AppSettings) -> Vec<u8> {
    let modern = req.style.trim().eq_ignore_ascii_case("modern");
    let office_header = crate::report_pdf::format_office_header_line(settings);
    let footer_attr = crate::report_pdf::format_footer_attribution(&req.generated_by);
    let footer = format!(
        "{}  |  {}",
        footer_attr,
        chrono::Local::now().format("%d/%m/%Y %I:%M %p")
    );
    let mut doc = PdfDoc::new(req.landscape || req.columns.len() >= 8, footer, modern);

    if modern {
        doc.draw_modern_hero(&office_header, &req.title, &req.subtitle);
    } else {
        if !settings.office_name.trim().is_empty() {
            doc.draw_paragraph(settings.office_name.trim(), 10.5, Font::Bold, Align::Center, 2.5);
        }
        doc.draw_paragraph(&req.title, 11.5, Font::Bold, Align::Center, 2.5);
        if !req.subtitle.trim().is_empty() {
            doc.draw_paragraph(req.subtitle.trim(), 8.0, Font::Regular, Align::Center, 4.0);
        }
        doc.y -= 4.0;
    }
    doc.draw_table(&req.columns, &req.rows, req.totals.as_deref());
    doc.finish()
}

pub fn render_multi_section_pdf(req: &MultiSectionReportRequest, settings: &AppSettings) -> Vec<u8> {
    let modern = req.style.trim().eq_ignore_ascii_case("modern");
    let landscape = req.landscape || req.sections.iter().any(|s| s.columns.len() >= 7);
    let office_header = crate::report_pdf::format_office_header_line(settings);
    let footer_attr = crate::report_pdf::format_footer_attribution(&req.generated_by);
    let footer = format!(
        "{}  |  {}",
        footer_attr,
        chrono::Local::now().format("%d/%m/%Y %I:%M %p")
    );
    let mut doc = PdfDoc::new(landscape, footer, modern);

    if modern {
        doc.draw_modern_hero(&office_header, &req.title, &req.subtitle);
    } else {
        if !settings.office_name.trim().is_empty() {
            doc.draw_paragraph(settings.office_name.trim(), 10.5, Font::Bold, Align::Center, 2.5);
        }
        doc.draw_paragraph(&req.title, 11.5, Font::Bold, Align::Center, 2.5);
        if !req.subtitle.trim().is_empty() {
            doc.draw_paragraph(req.subtitle.trim(), 8.0, Font::Regular, Align::Center, 3.5);
        }
    }

    if !req.kpis.is_empty() {
        if modern {
            doc.draw_modern_kpis(&req.kpis);
        } else {
            doc.y -= 3.0;
            let kpi_cols: Vec<ReportPdfColumn> = req
                .kpis
                .iter()
                .map(|k| ReportPdfColumn {
                    label: k.label.clone(),
                    align: "center".into(),
                    width: 1.0,
                })
                .collect();
            let kpi_row: Vec<String> = req
                .kpis
                .iter()
                .map(|k| {
                    if k.sub.trim().is_empty() {
                        k.value.clone()
                    } else {
                        format!("{}\n{}", k.value, k.sub)
                    }
                })
                .collect();
            doc.draw_table(&kpi_cols, &[kpi_row], None);
            doc.y -= 6.0;
        }
    }

    for (idx, sec) in req.sections.iter().enumerate() {
        if sec.columns.is_empty() {
            continue;
        }
        if idx > 0 {
            doc.y -= 10.0;
        }
        if modern {
            doc.draw_modern_section_header(idx, &sec.title, &sec.subtitle);
        } else {
            doc.ensure_space(40.0);
            doc.draw_paragraph(&sec.title, 9.5, Font::Bold, Align::Left, 2.0);
            if !sec.subtitle.trim().is_empty() {
                doc.draw_paragraph(sec.subtitle.trim(), 7.5, Font::Regular, Align::Left, 3.0);
            }
        }
        if sec.rows.is_empty() {
            doc.draw_paragraph("No records in this section.", 8.0, Font::Regular, Align::Left, 3.0);
        } else {
            doc.draw_table(&sec.columns, &sec.rows, sec.totals.as_deref());
        }
    }

    doc.finish()
}

fn fmt_date_ddmmyyyy(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let date_part = trimmed.split('T').next().unwrap_or(trimmed).split(' ').next().unwrap_or(trimmed);
    let parts: Vec<&str> = date_part.split('-').collect();
    if parts.len() == 3 && parts[0].len() == 4 {
        return format!("{}/{}/{}", parts[2], parts[1], parts[0]);
    }
    date_part.to_string()
}

pub fn render_sanction_orders_pdf(bills: &[BillDetail], settings: &AppSettings) -> Vec<u8> {
    let footer = "WBIFMS Bill & Allotment Manager — Offline Sanction Order";
    let mut doc = PdfDoc::new(false, footer.to_string(), false);

    for (idx, bill) in bills.iter().enumerate() {
        if idx > 0 {
            doc.new_page();
        }
        doc.y -= 4.0;
        if !settings.office_name.trim().is_empty() {
            doc.draw_paragraph(settings.office_name.trim(), 12.0, Font::Bold, Align::Center, 2.5);
        }
        if !settings.office_address.trim().is_empty() {
            doc.draw_paragraph(settings.office_address.trim(), 9.0, Font::Regular, Align::Center, 2.0);
        }
        if !settings.office_email.trim().is_empty() {
            doc.draw_paragraph(settings.office_email.trim(), 8.5, Font::Regular, Align::Center, 2.0);
        }
        doc.y -= 2.0;
        doc.draw_line(doc.margin_x, doc.y, doc.page_w - doc.margin_x, doc.y, 1.0);
        doc.y -= 8.0;

        doc.draw_paragraph("ORDER", 11.5, Font::Bold, Align::Center, 6.0);

        let sanct_dt = fmt_date_ddmmyyyy(&bill.sanction_date);
        let bill_dt = fmt_date_ddmmyyyy(&bill.bill_date);
        doc.draw_paragraph(
            &format!(
                "Sanction Order No.: {}     |     Sanction Date: {}",
                if bill.sanction_order_no.trim().is_empty() { "-" } else { bill.sanction_order_no.trim() },
                if sanct_dt.is_empty() { "-" } else { &sanct_dt }
            ),
            9.0,
            Font::Bold,
            Align::Left,
            3.0,
        );
        doc.draw_paragraph(
            &format!(
                "Bill No.: {}     |     Bill Date: {}     |     Bill Type: {}     |     FY: {}",
                bill.bill_no,
                if bill_dt.is_empty() { "-" } else { &bill_dt },
                bill.bill_type,
                bill.financial_year
            ),
            8.5,
            Font::Regular,
            Align::Left,
            3.0,
        );
        doc.draw_paragraph(
            &format!(
                "Head of Account: {}{}",
                bill.hoa_accounting,
                if bill.hoa_description.trim().is_empty() {
                    String::new()
                } else {
                    format!("  ({})", bill.hoa_description.trim())
                }
            ),
            8.5,
            Font::Regular,
            Align::Left,
            6.0,
        );

        let gross_str = format!("Rs. {}", format_inr_compact(bill.total_amount));
        let net_str = format!("Rs. {}", format_inr_compact(bill.net_amount));
        let has_ded = bill.it_deduction > 0.004
            || bill.cess_deduction > 0.004
            || bill.cgst_deduction > 0.004
            || bill.sgst_deduction > 0.004
            || bill.sd_deduction > 0.004;

        let body_text = format!(
            "Administrative approval and financial sanction is hereby accorded for drawal of {} ({}) towards {} debitable to Head of Account {}.",
            gross_str,
            bill.total_amount_words,
            if bill.purpose_text.trim().is_empty() {
                "approved office expenditure"
            } else {
                bill.purpose_text.trim()
            },
            bill.hoa_accounting
        );
        doc.draw_paragraph(&body_text, 9.5, Font::Regular, Align::Left, 4.0);
        doc.y -= 6.0;

        if !bill.beneficiaries.is_empty() {
            doc.draw_paragraph("Beneficiary / Payee Details:", 9.0, Font::Bold, Align::Left, 2.5);
            let has_grn = bill
                .beneficiaries
                .iter()
                .any(|b| !b.grn_number.trim().is_empty() || !b.challan_no.trim().is_empty());
            let cols = if has_grn {
                vec![
                    ReportPdfColumn { label: "Sl.".into(), align: "center".into(), width: 0.5 },
                    ReportPdfColumn { label: "Beneficiary / Payee".into(), align: "left".into(), width: 2.6 },
                    ReportPdfColumn { label: "GRN / Challan".into(), align: "left".into(), width: 1.6 },
                    ReportPdfColumn { label: "Date".into(), align: "center".into(), width: 1.0 },
                    ReportPdfColumn { label: "Amount (Rs.)".into(), align: "right".into(), width: 1.2 },
                ]
            } else {
                vec![
                    ReportPdfColumn { label: "Sl.".into(), align: "center".into(), width: 0.5 },
                    ReportPdfColumn { label: "Beneficiary / Payee".into(), align: "left".into(), width: 4.5 },
                    ReportPdfColumn { label: "Amount (Rs.)".into(), align: "right".into(), width: 1.4 },
                ]
            };
            let rows: Vec<Vec<String>> = bill
                .beneficiaries
                .iter()
                .enumerate()
                .map(|(i, b)| {
                    if has_grn {
                        let ref_txt = [b.grn_number.trim(), b.challan_no.trim()]
                            .iter()
                            .filter(|s| !s.is_empty())
                            .copied()
                            .collect::<Vec<_>>()
                            .join(" / ");
                        vec![
                            (i + 1).to_string(),
                            b.beneficiary_name.clone(),
                            ref_txt,
                            fmt_date_ddmmyyyy(&b.challan_date),
                            format_inr_compact(b.amount),
                        ]
                    } else {
                        vec![
                            (i + 1).to_string(),
                            b.beneficiary_name.clone(),
                            format_inr_compact(b.amount),
                        ]
                    }
                })
                .collect();
            let totals = if has_grn {
                vec!["".into(), "TOTAL".into(), "".into(), "".into(), format_inr_compact(bill.total_amount)]
            } else {
                vec!["".into(), "TOTAL".into(), format_inr_compact(bill.total_amount)]
            };
            doc.draw_table(&cols, &rows, Some(&totals));
            doc.y -= 8.0;
        }

        if !bill.ftos.is_empty() {
            doc.draw_paragraph("FTO Breakdown:", 9.0, Font::Bold, Align::Left, 2.5);
            let cols = vec![
                ReportPdfColumn { label: "Sl.".into(), align: "center".into(), width: 0.5 },
                ReportPdfColumn { label: "FTO No.".into(), align: "left".into(), width: 2.6 },
                ReportPdfColumn { label: "Gross (Rs.)".into(), align: "right".into(), width: 1.1 },
                ReportPdfColumn { label: "Deductions (Rs.)".into(), align: "right".into(), width: 1.1 },
                ReportPdfColumn { label: "Net (Rs.)".into(), align: "right".into(), width: 1.1 },
            ];
            let rows: Vec<Vec<String>> = bill
                .ftos
                .iter()
                .enumerate()
                .map(|(i, f)| {
                    let ded = f.it_deduction
                        + f.cess_deduction
                        + f.cgst_deduction
                        + f.sgst_deduction
                        + f.sd_deduction;
                    vec![
                        (i + 1).to_string(),
                        f.fto_no.clone(),
                        format_inr_compact(f.fto_amount),
                        format_inr_compact(ded),
                        format_inr_compact((f.fto_amount - ded).max(0.0)),
                    ]
                })
                .collect();
            doc.draw_table(&cols, &rows, None);
            doc.y -= 8.0;
        }

        if has_ded {
            doc.draw_paragraph("Deductions Summary:", 9.0, Font::Bold, Align::Left, 2.5);
            let cols = vec![
                ReportPdfColumn { label: "Particulars".into(), align: "left".into(), width: 3.5 },
                ReportPdfColumn { label: "Amount (Rs.)".into(), align: "right".into(), width: 1.5 },
            ];
            let mut rows = vec![vec!["Gross Amount".into(), format_inr_compact(bill.total_amount)]];
            if bill.it_deduction > 0.004 {
                rows.push(vec!["Less: Income Tax (IT)".into(), format_inr_compact(bill.it_deduction)]);
            }
            if bill.cess_deduction > 0.004 {
                rows.push(vec!["Less: Labour Welfare Cess".into(), format_inr_compact(bill.cess_deduction)]);
            }
            if bill.cgst_deduction > 0.004 {
                rows.push(vec!["Less: CGST".into(), format_inr_compact(bill.cgst_deduction)]);
            }
            if bill.sgst_deduction > 0.004 {
                rows.push(vec!["Less: SGST".into(), format_inr_compact(bill.sgst_deduction)]);
            }
            if bill.sd_deduction > 0.004 {
                rows.push(vec!["Less: Security Deposit (SD)".into(), format_inr_compact(bill.sd_deduction)]);
            }
            let totals = vec!["Net Payable Amount".into(), format_inr_compact(bill.net_amount)];
            doc.draw_table(&cols, &rows, Some(&totals));
            doc.y -= 6.0;
            doc.draw_paragraph(
                &format!("Net Amount in Words: {}", rupees_to_words(bill.net_amount)),
                9.0,
                Font::Bold,
                Align::Left,
                3.0,
            );
            doc.draw_paragraph(
                &format!("Gross Amount in Words: {} ({})", bill.total_amount_words, net_str),
                8.5,
                Font::Regular,
                Align::Left,
                4.0,
            );
        } else {
            doc.draw_paragraph(
                &format!("Amount in Words: {}", bill.total_amount_words),
                9.0,
                Font::Bold,
                Align::Left,
                4.0,
            );
        }

        if !bill.allotment_charges.is_empty() {
            doc.y -= 6.0;
            doc.draw_paragraph("Allotment(s) Charged:", 8.5, Font::Bold, Align::Left, 2.5);
            let cols = vec![
                ReportPdfColumn { label: "Allotment ID".into(), align: "left".into(), width: 1.6 },
                ReportPdfColumn { label: "Memo No.".into(), align: "left".into(), width: 2.0 },
                ReportPdfColumn { label: "Date".into(), align: "center".into(), width: 1.1 },
                ReportPdfColumn { label: "Charged (Rs.)".into(), align: "right".into(), width: 1.3 },
            ];
            let rows: Vec<Vec<String>> = bill
                .allotment_charges
                .iter()
                .map(|a| {
                    vec![
                        a.wbifms_allotment_id.clone(),
                        a.memo_no.clone(),
                        fmt_date_ddmmyyyy(&a.allotment_date),
                        format_inr_compact(a.amount_charged),
                    ]
                })
                .collect();
            doc.draw_table(&cols, &rows, None);
        }

        doc.ensure_space(72.0);
        doc.y -= 36.0;
        let sig_office = if settings.signature_office_name.trim().is_empty() {
            settings.office_name.trim()
        } else {
            settings.signature_office_name.trim()
        };
        let sig_x = doc.page_w - doc.margin_x - 210.0;
        doc.draw_text_aligned(sig_x, 210.0, doc.y, 9.5, Font::Bold, Align::Center, settings.ddo_designation.trim());
        doc.y -= 13.0;
        doc.draw_text_aligned(sig_x, 210.0, doc.y, 9.0, Font::Bold, Align::Center, sig_office);
        if !settings.ddo_code.trim().is_empty() {
            doc.y -= 12.0;
            doc.draw_text_aligned(
                sig_x,
                210.0,
                doc.y,
                8.0,
                Font::Regular,
                Align::Center,
                &format!("DDO Code: {}", settings.ddo_code.trim()),
            );
        }
    }

    doc.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{BeneficiaryRow, ReportKpiItem, ReportSectionData};

    fn sample_settings() -> AppSettings {
        AppSettings {
            output_base_dir: String::new(),
            office_name: "Office of the BDO".into(),
            office_address: "Krishnagar-I, Nadia".into(),
            office_email: "bdo@example.gov.in".into(),
            ddo_designation: "Block Development Officer".into(),
            signature_office_name: String::new(),
            ddo_code: "NADBDO001".into(),
            treasury_name: "Krishnagar Treasury".into(),
            treasury_address: String::new(),
            emblem_path: String::new(),
            auto_backup_dir: String::new(),
            download_dir: String::new(),
            backup_keep_count: 14,
            office_unit_name: String::new(),
            gp_names_csv: String::new(),
            typst_binary_path: String::new(),
            default_fy: "2026-2027".into(),
        }
    }

    #[test]
    fn renders_valid_multipage_report_pdf() {
        let rows: Vec<Vec<String>> = (1..=80)
            .map(|i| vec![i.to_string(), format!("BILL/{:03}", i), format!("₹{}.00", i * 150)])
            .collect();
        let req = ReportPdfRequest {
            filename_prefix: "Test".into(),
            title: "MULTI-PAGE PURE RUST REPORT".into(),
            subtitle: "FY 2026-2027".into(),
            landscape: false,
            style: "classic".into(),
            generated_by: "MAIN ADMIN".into(),
            columns: vec![
                ReportPdfColumn { label: "Sl.".into(), align: "right".into(), width: 0.6 },
                ReportPdfColumn { label: "Bill No".into(), align: "left".into(), width: 1.5 },
                ReportPdfColumn { label: "Amount".into(), align: "right".into(), width: 1.2 },
            ],
            rows,
            totals: Some(vec!["".into(), "TOTAL".into(), "₹486000.00".into()]),
        };
        let bytes = render_report_pdf(&req, &sample_settings());
        assert!(bytes.starts_with(b"%PDF-1.4"));
        assert!(bytes.windows(5).any(|w| w == b"%%EOF"));
        let txt = String::from_utf8_lossy(&bytes);
        assert!(txt.contains("Page 2 of"));
        assert_eq!(txt.matches("Page 1 of").count(), 1);
        assert_eq!(txt.matches("Page 2 of").count(), 1);
        assert!(txt.contains("/Subtype /Image"));
        assert!(txt.contains("/SMask 6 0 R"));
        assert!(txt.contains("/Im1 Do"));
        assert!(txt.contains("Rs."));
    }

    #[test]
    fn renders_valid_multi_section_and_sanction_pdf() {
        let mreq = MultiSectionReportRequest {
            filename_prefix: "Multi".into(),
            title: "COMBINED SUMMARY".into(),
            subtitle: "FY 2026-2027".into(),
            landscape: true,
            style: "modern".into(),
            generated_by: "MAIN ADMIN".into(),
            kpis: vec![ReportKpiItem { label: "Bills".into(), value: "12".into(), sub: "".into() }],
            sections: vec![ReportSectionData {
                sheet_name: "S1".into(),
                title: "Section 1".into(),
                subtitle: "Details".into(),
                columns: vec![ReportPdfColumn { label: "Name".into(), align: "left".into(), width: 1.0 }],
                rows: vec![vec!["Test Agency (Pvt) Ltd".into()]],
                totals: None,
            }],
        };
        let mbytes = render_multi_section_pdf(&mreq, &sample_settings());
        assert!(mbytes.starts_with(b"%PDF-1.4"));
        assert!(mbytes.windows(5).any(|w| w == b"%%EOF"));
        let mtxt = String::from_utf8_lossy(&mbytes);
        assert!(!mtxt.contains("DESIGNER REPORT"));
        assert!(!mtxt.contains("DESIGNER EDITION"));
        assert!(!mtxt.contains("WBIFMS Bill & Allotment Manager"));
        assert!(mtxt.contains("REPORT GENERATED BY MAIN ADMIN"));
        assert!(mtxt.contains("OFFICE OF THE BDO"));
        assert!(mtxt.contains("KRISHNAGAR-I, NADIA"));
        assert!(mtxt.contains("BDO@EXAMPLE.GOV.IN"));
        assert!(mtxt.contains("0.118 0.227 0.541 rg"));

        let bill = BillDetail {
            bill_id: 1,
            bill_no: "0100001".into(),
            bill_date: "2026-08-11".into(),
            bill_type: "STANDARD".into(),
            sanction_order_no: "SO/001".into(),
            sanction_date: "2026-08-10".into(),
            hoa_accounting: "2515-00-101-001".into(),
            hoa_description: "Sample HOA".into(),
            financial_year: "2026-2027".into(),
            purpose_text: "Office stationery supply".into(),
            gp_name: String::new(),
            vbgramg_bill_type: String::new(),
            deduction_mode: String::new(),
            bill_status: "SUBMITTED".into(),
            file_prep_status: String::new(),
            bill_status_updated_at: String::new(),
            file_prep_status_updated_at: String::new(),
            total_amount: 10000.0,
            it_deduction: 200.0,
            cess_deduction: 0.0,
            cgst_deduction: 0.0,
            sgst_deduction: 0.0,
            sd_deduction: 500.0,
            by_transfer: 0.0,
            by_transfers: vec![],
            reference_no: String::new(),
            tr_form_no: String::new(),
            treasury_module: String::new(),
            token_no: String::new(),
            token_date: String::new(),
            tv_no: String::new(),
            tv_date: String::new(),
            cheque_no: String::new(),
            treasury_passed_date: String::new(),
            gross_amount_override: 0.0,
            net_amount: 9300.0,
            total_amount_words: "Rupees Ten Thousand Only".into(),
            beneficiaries: vec![BeneficiaryRow {
                id: 1,
                bill_no: "0100001".into(),
                beneficiary_name: "ABC Traders".into(),
                amount: 10000.0,
                grn_number: String::new(),
                challan_no: String::new(),
                challan_date: String::new(),
            }],
            ftos: vec![],
            allotment_charges: vec![],
            created_at: String::new(),
        };
        let sbytes = render_sanction_orders_pdf(&[bill], &sample_settings());
        assert!(sbytes.starts_with(b"%PDF-1.4"));
        assert!(sbytes.windows(5).any(|w| w == b"%%EOF"));
    }
}
