//! Text measuring with the embedded Liberation Sans (SIL Open Font License, `fonts/`),
//! metric-compatible with Arial, the font the riser SVG names. The sheet set PDF draws
//! with it, and the riser layout wraps its box lines by it.

use skrifa::instance::{LocationRef, Size};
use skrifa::metrics::GlyphMetrics;
use skrifa::{FontRef, MetadataProvider};

pub(crate) const REGULAR: &[u8] = include_bytes!("../fonts/LiberationSans-Regular.ttf");
pub(crate) const BOLD: &[u8] = include_bytes!("../fonts/LiberationSans-Bold.ttf");

/// Characters below this (Latin, Greek, and the ×, ≤, —, ² the sheets print) are looked
/// up in a table: the font's cmap and hmtx cost about 50 ns a character, and a large
/// sheet set measures and draws over 400 000 labels.
const TABLE_END: u32 = 0x2500;

/// Advance widths of the embedded fonts, to centre, fit and wrap text.
pub struct Metrics {
    regular: Face,
    bold: Face,
}

/// One font's glyph ids and advances (in ems).
struct Face {
    font: FontRef<'static>,
    metrics: GlyphMetrics<'static>,
    table: Vec<(u32, f32)>,
}

impl Face {
    fn load(data: &'static [u8]) -> Self {
        let font = FontRef::new(data).expect("bundled font");
        let metrics = font.glyph_metrics(Size::new(1.0), LocationRef::default());
        let mut face = Face {
            font,
            metrics,
            table: Vec::new(),
        };
        face.table = (0..TABLE_END)
            .map(|code| char::from_u32(code).map_or((0, 0.0), |c| face.lookup(c)))
            .collect();
        face
    }

    /// The glyph `c` draws as (.notdef, glyph 0, when unmapped) and its advance.
    fn glyph(&self, c: char) -> (u32, f32) {
        self.table
            .get(c as usize)
            .copied()
            .unwrap_or_else(|| self.lookup(c))
    }

    fn lookup(&self, c: char) -> (u32, f32) {
        let glyph = self.font.charmap().map(c).unwrap_or_default();
        (
            glyph.to_u32(),
            self.metrics.advance_width(glyph).unwrap_or(0.0),
        )
    }
}

impl Default for Metrics {
    fn default() -> Self {
        Self::new()
    }
}

impl Metrics {
    pub fn new() -> Self {
        Metrics {
            regular: Face::load(REGULAR),
            bold: Face::load(BOLD),
        }
    }

    /// Each character's glyph id and advance in ems, as the PDF draws them.
    pub(crate) fn glyphs<'a>(
        &'a self,
        text: &'a str,
        bold: bool,
    ) -> impl Iterator<Item = (usize, char, u32, f32)> + 'a {
        let face = if bold { &self.bold } else { &self.regular };
        text.char_indices().map(move |(i, c)| {
            let (glyph, advance) = face.glyph(c);
            (i, c, glyph, advance)
        })
    }

    /// Width of `text` at `size`, in the size's unit.
    pub fn width(&self, text: &str, size: f64, bold: bool) -> f64 {
        let em: f32 = self.glyphs(text, bold).map(|(.., advance)| advance).sum();
        f64::from(em) * size
    }

    /// Splits `text` into lines that fit `width` at `size`, between words. A word wider
    /// than `width` keeps a line of its own.
    pub(crate) fn wrap(&self, text: &str, width: f64, size: f64, bold: bool) -> Vec<String> {
        self.wrap_at(text, " ", width, size, bold)
    }

    /// Like [`Metrics::wrap`], but breaks a comma-separated list between its items first
    /// ("1 × 150 AT, 2 × 125 AT"), and only within an item that alone is too wide.
    pub(crate) fn wrap_list(&self, text: &str, width: f64, size: f64, bold: bool) -> Vec<String> {
        self.wrap_at(text, ", ", width, size, bold)
            .into_iter()
            .flat_map(|line| self.wrap(&line, width, size, bold))
            .collect()
    }

    fn em_width(&self, text: &str, bold: bool) -> f32 {
        self.glyphs(text, bold).map(|(.., advance)| advance).sum()
    }

    fn wrap_at(&self, text: &str, sep: &str, width: f64, size: f64, bold: bool) -> Vec<String> {
        let mut lines = vec![];
        let mut line = String::new();
        // The current line's width in ems, summed glyph by glyph in reading order —
        // the same order `width` sums a whole candidate line, so the break points are
        // unchanged. Tracking it (and appending in place) keeps wrapping linear in the
        // text instead of rebuilding and re-measuring the line for every word.
        let mut line_em = 0.0_f32;
        let trail = sep.trim_end();
        for word in text.split(sep) {
            let candidate_em = if line.is_empty() {
                self.em_width(word, bold)
            } else {
                let mut em = line_em;
                for advance in self.glyphs(sep, bold).map(|(.., advance)| advance) {
                    em += advance;
                }
                for advance in self.glyphs(word, bold).map(|(.., advance)| advance) {
                    em += advance;
                }
                em
            };
            if !line.is_empty() && f64::from(candidate_em) * size > width {
                // A list keeps its comma at the end of the broken line.
                lines.push(std::mem::replace(&mut line, word.to_string()) + trail);
                // Summed from zero, as a fresh line's own measure is.
                line_em = self.em_width(word, bold);
            } else {
                if !line.is_empty() {
                    line.push_str(sep);
                }
                line.push_str(word);
                line_em = candidate_em;
            }
        }
        if !line.is_empty() {
            lines.push(line);
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::Metrics;

    #[test]
    fn wraps_a_list_between_items_and_keeps_each_line_inside() {
        let m = Metrics::new();
        let text = "1 × 150 AT, 2 × 125 AT, 1 × 90 AT, 1 × 50 AT";
        let lines = m.wrap_list(text, 216.0, 12.0, false);
        assert!(lines.len() > 1, "{lines:?}");
        assert!(lines.iter().all(|l| m.width(l, 12.0, false) <= 216.0));
        // Nothing lost or reordered: the lines join back into the list.
        assert_eq!(lines.join(" "), text);
        assert!(lines[0].ends_with(','));
    }

    #[test]
    fn a_short_line_stays_whole_and_a_long_item_breaks_between_words() {
        let m = Metrics::new();
        assert_eq!(
            m.wrap_list("3P-Y · 400 V", 216.0, 12.0, false),
            ["3P-Y · 400 V"]
        );
        let long = "Secondary OCPD ≤ 2500 A over the allowed total of the mains";
        let lines = m.wrap_list(long, 120.0, 12.0, false);
        assert!(lines.len() > 1);
        assert!(lines.iter().all(|l| m.width(l, 12.0, false) <= 120.0));
        assert_eq!(lines.join(" "), long);
    }
}
