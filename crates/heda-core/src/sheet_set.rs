//! The permit sheet set as one PDF (#287): the riser diagram, every panelboard's
//! schedule of loads, and the voltage drop and short circuit computations, on PEC 2017
//! 1.3.1.1 drawing sheets with the 1.3.2.2 title block. Every value is the one the app
//! shows; values the engineer overrode are marked with an asterisk.
//!
//! The sheets are first laid out as plain drawing operations (the title blocks need the
//! final sheet count), then written with krilla, which embeds a subset of Liberation
//! Sans (SIL Open Font License, `fonts/`).

use crate::arc_flash::{self, Equipment};
use crate::cells::{self, is_three_phase, phase_labels, supply_description};
use crate::coordination::{Device, Pair, Status};
use crate::graph::Graph;
use crate::load_schedule::{load_row, LoadMemo, LoadRow};
use crate::model::{phases, Node};
use crate::num;
use crate::phases::{supply_phase_of, ALL_PHASES};
use crate::riser::{
    RiserBox, RiserLabel, RiserLayout, Tick, BREAKER_HEIGHT, LINE, SYMBOL_HEIGHT, SYMBOL_WIDTH,
    TRANSFORMER_HEIGHT,
};
use crate::schedule;
use crate::short_circuit::{InterruptingRatingStatus, ShortCircuitRow};
use crate::text::{Metrics, BOLD, REGULAR};
use crate::voltage_drop::VoltageDropRow;
use krilla::geom::{PathBuilder, Point, Transform};
use krilla::metadata::Metadata;
use krilla::page::PageSettings;
use krilla::paint::{Fill, Stroke};
use krilla::text::{Font, GlyphId, KrillaGlyph};
use krilla::Document;
use serde::Deserialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

const PT_PER_MM: f64 = 72.0 / 25.4;
/// Border around the sheet, mm.
const BORDER: f64 = 10.0;
/// PEC 2017 1.3.2.2: "a standard strip of 40 mm high at the bottom of the sheet".
const TITLE_BLOCK_HEIGHT: f64 = 40.0;
const GAP: f64 = 6.0;
const OVERRIDE_NOTE: &str = "* Set by the engineer (override), not the computed value.";
/// Riser scale, mm per layout px: fit the sheet when the diagram is small, never below readable.
const RISER_MAX_SCALE: f64 = 0.45;
const RISER_MIN_SCALE: f64 = 0.18;

/// PEC 2017 1.3.1.1(C): A3 sheets only up to this load, for a dwelling unit of at most 50 m²
/// (the project's `small_dwelling`, which heda cannot measure).
pub const A3_SHEET_MAX_VA: f64 = 3680.0;

/// The drawing sheet sizes of PEC 2017 1.3.1.1, landscape (width, height) in mm: (A) the
/// standard sizes, and (C) A3 for a dwelling of at most 50 m² and 3680 VA.
pub fn sheet_size(value: Option<&str>) -> (f64, f64) {
    match value {
        Some("600x900") => (900.0, 600.0),
        Some("500x760") => (760.0, 500.0),
        Some("A3") => (420.0, 297.0),
        _ => (1000.0, 760.0),
    }
}

/// What the title block carries per project, PEC 2017 1.3.2.2 (A), (B), (D).
#[derive(Debug, Clone, Default, Deserialize)]
pub struct TitleBlock {
    #[serde(default)]
    pub location: Option<String>,
    #[serde(default)]
    pub owner_name: Option<String>,
    #[serde(default)]
    pub owner_address: Option<String>,
    #[serde(default)]
    pub engineer_name: Option<String>,
    #[serde(default)]
    pub prc_license_number: Option<String>,
    #[serde(default)]
    pub prc_license_validity: Option<String>,
    #[serde(default)]
    pub ptr_number: Option<String>,
    #[serde(default)]
    pub tin: Option<String>,
    #[serde(default)]
    pub sheet_size: Option<String>,
}

/// Everything the sheet set prints, read from the session.
pub struct SheetSetInputs<'a> {
    pub graph: &'a Graph,
    pub docs: &'a HashMap<String, Value>,
    pub rows: &'a mut LoadMemo,
    pub voltage_drops: Vec<VoltageDropRow>,
    pub short_circuits: Vec<ShortCircuitRow>,
    /// The selective coordination pairs (`coordination::coordination`).
    pub coordination: Vec<Pair>,
    /// The arc-flash hazard analysis (`arc_flash::arc_flash`); empty for dwelling units.
    pub arc_flash: Vec<arc_flash::Row>,
    pub riser: RiserLayout,
    pub title_block: TitleBlock,
    pub project_name: String,
    /// Date drawn, PEC 2017 1.3.2.2(E).
    pub date: String,
}

// ---------------------------------------------------------------------------------------
// Text

impl Metrics {
    /// `text` as glyphs one per character, advanced by the font's own widths. These are
    /// short Latin labels, so a full shaper (krilla's `draw_text`) adds nothing but time.
    fn krilla_glyphs(&self, text: &str, bold: bool) -> Vec<KrillaGlyph> {
        self.glyphs(text, bold)
            .map(|(i, c, glyph, advance)| {
                KrillaGlyph::new(
                    GlyphId::new(glyph),
                    advance,
                    0.0,
                    0.0,
                    0.0,
                    i..i + c.len_utf8(),
                    None,
                )
            })
            .collect()
    }
}

fn num(value: f64) -> String {
    num::display(value)
}

/// The app's `dashIfNone`: -1, absent or NaN print as "-".
fn dash(value: Option<f64>) -> String {
    match value {
        Some(v) if v != -1.0 && !v.is_nan() => num(v),
        _ => "-".into(),
    }
}

/// Fault current in whole amperes with thousands separators; a dash without a source.
fn amperes(value: Option<f64>) -> String {
    let Some(value) = value else {
        return "—".into();
    };
    let digits = format!("{}", value.round() as i64);
    let (sign, digits) = digits
        .strip_prefix('-')
        .map_or(("", digits.as_str()), |d| ("-", d));
    let mut grouped = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(c);
    }
    format!("{sign}{grouped}")
}

/// Per-unit and ohm values to four decimals; a dash when absent.
fn impedance(value: Option<f64>) -> String {
    value.map_or_else(|| "—".into(), |v| format!("{v:.4}"))
}

/// The least interrupting rating a breaker needs (PEC 2017 1.10.1.9), kA rounded up to 0.1.
fn required_ka(fault_current: Option<f64>) -> String {
    fault_current.map_or_else(
        || "—".into(),
        |fc| format!("{:.1}", (fc / 100.0).ceil() / 10.0),
    )
}

fn status_label(status: InterruptingRatingStatus) -> &'static str {
    match status {
        InterruptingRatingStatus::Ok => "OK",
        InterruptingRatingStatus::UnderRated => "UNDER-RATED",
        InterruptingRatingStatus::NoSource => "NO SOURCE",
    }
}

/// A stored value as the app prints it: text as typed, numbers in their shortest form.
fn doc_value(docs: &HashMap<String, Value>, id: &str, key: &str) -> Option<String> {
    match docs.get(id)?.get(key)? {
        Value::String(text) => Some(text.clone()),
        Value::Number(n) => n.as_f64().map(num),
        _ => None,
    }
}

// ---------------------------------------------------------------------------------------
// Drawing operations, in mm with the origin at the top left of the sheet

#[derive(Debug, Clone, Copy, PartialEq)]
enum Align {
    Left,
    Center,
}

#[derive(Debug, Clone)]
enum Op {
    /// Straight segments, stroked at a width.
    Lines(f64, Vec<[f64; 4]>),
    Rect([f64; 4], f64),
    /// A cubic Bézier: start, then control, control, end per segment.
    Curve(Vec<[f64; 2]>, f64),
    Circle([f64; 3], bool),
    /// A filled polygon.
    Polygon(Vec<[f64; 2]>),
    Text {
        at: [f64; 2],
        size: f64,
        bold: bool,
        text: String,
    },
    /// Operations clipped to a rectangle and moved by a transform (a b c d e f).
    Group {
        clip: [f64; 4],
        transform: [f64; 6],
        ops: Vec<Op>,
    },
}

struct Sheet {
    title: String,
    ops: Vec<Op>,
    marked: bool,
}

/// Sheets of one size, a cursor down the drawing area, and the text metrics.
struct Writer {
    width: f64,
    height: f64,
    font: f64,
    sheets: Vec<Sheet>,
    y: f64,
    metrics: Metrics,
}

impl Writer {
    fn left(&self) -> f64 {
        BORDER + GAP
    }
    fn right(&self) -> f64 {
        self.width - BORDER - GAP
    }
    fn top(&self) -> f64 {
        BORDER + GAP
    }
    /// Above the title block, leaving a line for the override note.
    fn bottom(&self) -> f64 {
        self.height - BORDER - TITLE_BLOCK_HEIGHT - GAP - self.font * 2.0
    }

    fn ops(&mut self) -> &mut Vec<Op> {
        &mut self.sheets.last_mut().expect("a sheet").ops
    }

    /// Starts a sheet; `title` goes in its title block (PEC 2017 1.3.2.2(C)).
    fn start(&mut self, title: &str) {
        self.sheets.push(Sheet {
            title: title.into(),
            ops: Vec::new(),
            marked: false,
        });
        self.y = self.top();
    }

    /// Moves to a new sheet of the same title unless `height` still fits.
    fn fit(&mut self, height: f64) {
        if self.y + height > self.bottom() {
            let title = self
                .sheets
                .last()
                .map(|s| s.title.clone())
                .unwrap_or_default();
            self.start(&title);
        }
    }

    fn text(&mut self, x: f64, y: f64, text: &str, size: f64, bold: bool, align: Align) {
        if text.is_empty() {
            return;
        }
        let x = match align {
            Align::Left => x,
            Align::Center => x - self.metrics.width(text, size, bold) / 2.0,
        };
        self.ops().push(Op::Text {
            at: [x, y],
            size,
            bold,
            text: text.into(),
        });
    }

    /// A heading line at the cursor, wrapped between words to the sheet's width: notes
    /// (the general notes, a row's warnings) run longer than one line.
    fn heading(&mut self, text: &str, bold: bool) {
        let font = self.font;
        let size = font * if bold { 1.2 } else { 1.0 };
        let mut lines = self
            .metrics
            .wrap(text, self.right() - self.left(), size, bold);
        if lines.is_empty() {
            lines.push(String::new());
        }
        for line in lines {
            self.fit(font * 2.0);
            self.y += font * 1.6;
            let (x, y) = (self.left(), self.y);
            self.text(x, y, &line, size, bold, Align::Left);
        }
    }
}

// ---------------------------------------------------------------------------------------
// Tables

/// A header group: its text, and its columns' own headers (none for a single column).
struct Header {
    text: String,
    subs: Vec<String>,
}

fn header(text: &str, subs: &[&str]) -> Header {
    Header {
        text: text.into(),
        subs: subs.iter().map(|s| s.to_string()).collect(),
    }
}

impl Header {
    fn cols(&self) -> usize {
        self.subs.len().max(1)
    }
}

#[derive(Default)]
struct Row {
    cells: Vec<String>,
    /// Cells holding an engineer's override instead of the computed value.
    marks: Vec<bool>,
    bold: bool,
}

impl Row {
    fn cell(&self, i: usize) -> String {
        let text = self.cells.get(i).cloned().unwrap_or_default();
        if self.marks.get(i).copied().unwrap_or(false) {
            format!("{text}*")
        } else {
            text
        }
    }
}

/// A table at the cursor, columns sized to their text and shrunk to the sheet's width;
/// it continues on the next sheet under "`caption` (cont.)" with its header repeated.
fn table(w: &mut Writer, caption: &str, headers: &[Header], rows: &[Row]) {
    let base = w.font;
    let subs: Vec<&str> = headers
        .iter()
        .flat_map(|h| {
            if h.subs.is_empty() {
                vec![h.text.as_str()]
            } else {
                h.subs.iter().map(String::as_str).collect()
            }
        })
        .collect();
    let mut widths: Vec<f64> = subs
        .iter()
        .enumerate()
        .map(|(i, sub)| {
            rows.iter()
                .map(|row| w.metrics.width(&row.cell(i), base, row.bold))
                .fold(w.metrics.width(sub, base, true), f64::max)
        })
        .collect();
    // A group's own text widens its columns when they are narrower than it.
    let mut column = 0;
    for h in headers {
        let span: f64 = widths[column..column + h.cols()].iter().sum();
        let need = w.metrics.width(&h.text, base, true) - span;
        if !h.subs.is_empty() && need > 0.0 {
            for width in &mut widths[column..column + h.cols()] {
                *width += need / h.cols() as f64;
            }
        }
        column += h.cols();
    }
    let pad = base * 0.8;
    let natural: f64 = widths.iter().map(|width| width + pad * 2.0).sum();
    let scale = ((w.right() - w.left()) / natural).min(1.0);
    let font = base * scale;
    let row_height = font * 1.8;
    let mut edges = vec![w.left()];
    for width in &widths {
        edges.push(edges.last().unwrap() + (width + pad * 2.0) * scale);
    }
    let total = edges.last().unwrap() - w.left();

    let next_sheet = |w: &mut Writer| {
        let title = w.sheets.last().map(|s| s.title.clone()).unwrap_or_default();
        w.start(&title);
        w.heading(&format!("{caption} (cont.)"), true);
    };
    let draw_header = |w: &mut Writer| {
        if w.y + row_height * 3.0 > w.bottom() {
            next_sheet(w);
        }
        let top = w.y + row_height * 0.5;
        let left = w.left();
        let mut lines = vec![];
        let mut i = 0;
        for h in headers {
            let (l, r) = (edges[i], edges[i + h.cols()]);
            lines.push([r, top, r, top + row_height * 2.0]);
            if h.subs.is_empty() {
                w.text(
                    (l + r) / 2.0,
                    top + row_height * 1.2,
                    &h.text,
                    font,
                    true,
                    Align::Center,
                );
            } else {
                w.text(
                    (l + r) / 2.0,
                    top + row_height * 0.7,
                    &h.text,
                    font,
                    true,
                    Align::Center,
                );
                lines.push([l, top + row_height, r, top + row_height]);
                for (j, sub) in h.subs.iter().enumerate() {
                    let (sl, sr) = (edges[i + j], edges[i + j + 1]);
                    if j > 0 {
                        lines.push([sl, top + row_height, sl, top + row_height * 2.0]);
                    }
                    w.text(
                        (sl + sr) / 2.0,
                        top + row_height * 1.7,
                        sub,
                        font,
                        true,
                        Align::Center,
                    );
                }
            }
            i += h.cols();
        }
        w.ops()
            .push(Op::Rect([left, top, total, row_height * 2.0], 0.25));
        w.ops().push(Op::Lines(0.25, lines));
        w.y = top + row_height * 2.0;
    };

    draw_header(w);
    for row in rows {
        if w.y + row_height > w.bottom() {
            next_sheet(w);
            draw_header(w);
        }
        let top = w.y;
        let mut lines = vec![];
        for i in 0..edges.len() - 1 {
            let (l, r) = (edges[i], edges[i + 1]);
            if i > 0 {
                lines.push([l, top, l, top + row_height]);
            }
            if row.marks.get(i).copied().unwrap_or(false) {
                w.sheets.last_mut().unwrap().marked = true;
            }
            w.text(
                (l + r) / 2.0,
                top + row_height * 0.68,
                &row.cell(i),
                font,
                row.bold,
                Align::Center,
            );
        }
        let left = w.left();
        let stroke = if row.bold { 0.35 } else { 0.15 };
        w.ops()
            .push(Op::Rect([left, top, total, row_height], stroke));
        w.ops().push(Op::Lines(0.15, lines));
        w.y += row_height;
    }
    w.y += row_height;
}

// ---------------------------------------------------------------------------------------
// Schedules of loads, PEC 2017 1.3.2.1(E): the columns the app and the Excel export show

fn schedule_headers(panel_phase: Option<&str>) -> Vec<Header> {
    let mut headers = vec![
        header("CKT NO.", &[]),
        header("LOAD DESCRIPTION", &[]),
        header("VOLTAGE (V)", &[]),
        header("APPARENT POWER (VA)", &[]),
        header("CURRENT (A)", &[]),
    ];
    if is_three_phase(panel_phase) {
        let title = if panel_phase == Some(phases::THREE_PHASE_DELTA) {
            "VA PER LINE PAIR"
        } else {
            "VA PER PHASE"
        };
        headers.push(header("PHASE", &[]));
        headers.push(header(title, phase_labels(panel_phase)));
    }
    headers.extend([
        header("CIRCUIT BREAKER", &["AT", "AF", "Pole", "KAIC"]),
        header("CONDUCTOR", &["Sets", "Qty", "Size (mm²)", "Insulation"]),
        header("EGC", &["Size", "Insulation"]),
        header("CONDUIT", &["Size", "Type"]),
    ]);
    headers
}

/// One circuit's cells, or a panel's totals (`total`), in `schedule_headers` order.
fn schedule_row(
    node: &Node,
    row: &LoadRow,
    docs: &HashMap<String, Value>,
    panel_phase: Option<&str>,
    total: bool,
) -> Row {
    let overridden = |value: Option<f64>| num::positive(value).is_some();
    let or_na = |value: Option<String>| {
        if total {
            value.unwrap_or_else(|| "N/A".into())
        } else {
            value.unwrap_or_default()
        }
    };
    let mut cells = vec![];
    let mut marks = vec![];
    let mut push = |cell: String, mark: bool| {
        cells.push(cell);
        marks.push(mark);
    };
    if total {
        push("TOTAL".into(), false);
        push("MAIN".into(), false);
    } else {
        push(node.circuit_number.map(num).unwrap_or_default(), false);
        push(row.load_description.clone(), false);
    }
    push(num(row.voltage), false);
    push(num(row.va), false);
    // The schedule's footer shows the panel current to 0.01 A.
    push(
        if total {
            format!("{:.2}", row.current)
        } else {
            num(row.current)
        },
        false,
    );
    if is_three_phase(panel_phase) {
        push(
            if total {
                ALL_PHASES.into()
            } else {
                row.phase.clone()
            },
            false,
        );
        for label in phase_labels(panel_phase) {
            let cell = if total {
                num(num::round(cells::share(row, label).unwrap_or(0.0), 2))
            } else {
                cells::phase_va(row, label).text()
            };
            push(cell, false);
        }
    }
    push(cells::trip(row.at).text(), overridden(node.overrided_at));
    push(
        cells::frame(row.ampere_frames).text(),
        overridden(node.overrided_ampere_frames),
    );
    push(or_na(doc_value(docs, &node.id, "pole")), false);
    push(or_na(doc_value(docs, &node.id, "kaic")), false);
    push(or_na(node.conductor_sets.map(num)), false);
    push(or_na(node.conductor_qty.map(num)), false);
    push(
        cells::size(row.conductor_size).text(),
        overridden(node.overrided_conductor_size),
    );
    push(or_na(node.conductor_insulation.clone()), false);
    push(
        cells::egc(row.egc_size).text(),
        overridden(node.overrided_egc_size),
    );
    push(or_na(doc_value(docs, &node.id, "egc_insulation")), false);
    push(
        cells::conduit(row.conduit_size).text(),
        overridden(node.overrided_conduit_size),
    );
    push(or_na(node.conduit_type.clone()), false);
    Row {
        cells,
        marks,
        bold: total,
    }
}

fn draw_schedules(w: &mut Writer, input: &mut SheetSetInputs) {
    let Some(root) = input.graph.root() else {
        return;
    };
    let root_phase = root
        .highest_unit_form
        .as_ref()
        .and_then(|form| form.phase.clone());
    w.start("SCHEDULE OF LOADS");
    let mut first = true;
    // The supply first, then every panel below it, each before its subtree.
    let order: Vec<&Node> = std::iter::once(root)
        .chain(
            input
                .graph
                .preorder(root)
                .into_iter()
                .filter(|node| node.node_type == "panel"),
        )
        .collect();
    for node in order {
        let graph = input.graph;
        let panel_phase = supply_phase_of(Some(node))
            .map(str::to_owned)
            .or_else(|| root_phase.clone());
        let panel_phase = panel_phase.as_deref();
        let total = load_row(graph, node, input.rows);
        let loads: Vec<(&Node, LoadRow)> = graph
            .children(&node.id)
            .map(|child| (child, load_row(graph, child, input.rows)))
            .collect();
        // Keep a schedule's heading with at least its header and a row.
        if !first {
            let font = w.font;
            w.fit(font * 16.0);
        }
        first = false;
        let name = node
            .schedule_name()
            .unwrap_or_else(|| "Unknown Panel".into());
        let from = if node.node_type == "root" {
            "--".to_string()
        } else {
            node.parent_id
                .as_deref()
                .and_then(|id| graph.get(id))
                .and_then(Node::schedule_name)
                .unwrap_or_else(|| "--".into())
        };
        let caption = format!("PANELBOARD SCHEDULE: {name}");
        w.heading(&caption, true);
        w.heading(
            &format!("SUPPLY: {}", supply_description(panel_phase)),
            false,
        );
        w.heading(&format!("FROM: {from}"), false);
        if let (true, Some(unbalance)) = (is_three_phase(panel_phase), total.unbalance) {
            w.heading(&format!("UNBALANCE: {} %", num(unbalance)), false);
        }
        // PEC 2017 1.3.2.1(E)(3)(e): "phase loading indicating full load line current".
        if let Some(lines) = schedule::line_currents(&total).filter(|_| is_three_phase(panel_phase))
        {
            w.heading(
                &format!("LINE CURRENT: {}", schedule::line_currents_text(lines)),
                false,
            );
        }
        // A last column for the motors' overload relays (PEC 2017 4.30.3.2(A)(1)), only on
        // a schedule with a motor whose nameplate current is given.
        let overload = loads.iter().any(|(_, row)| row.overload.is_some());
        let with_overload = |mut row: Row, value: String| {
            if overload {
                row.cells.push(value);
                row.marks.push(false);
            }
            row
        };
        // PEC 2017 1.3.2.1(E)(2)(c), (e): lighting and receptacle outlets per circuit, only
        // on a schedule that has such a circuit.
        let outlets = loads
            .iter()
            .any(|(child, _)| schedule::outlets(child) != (None, None));
        let extra = |mut row: Row, overload_cell: String, counts: (Option<f64>, Option<f64>)| {
            row = with_overload(row, overload_cell);
            if outlets {
                for count in [counts.0, counts.1] {
                    row.cells.push(count.map(num).unwrap_or_default());
                    row.marks.push(false);
                }
            }
            row
        };
        let mut rows: Vec<Row> = loads
            .iter()
            .map(|(child, row)| {
                let cells = schedule_row(child, row, input.docs, panel_phase, false);
                extra(
                    cells,
                    row.overload.map(num).unwrap_or_default(),
                    schedule::outlets(child),
                )
            })
            .collect();
        // The root is the supply, not a panelboard: it has no main of its own to total
        // (the service disconnect is the panel it feeds; 2.30.6.10 sets its minimum rating).
        let mut rows_of: Vec<&LoadRow> = loads.iter().map(|(_, row)| row).collect();
        if node.node_type != "root" {
            let cells = schedule_row(node, &total, input.docs, panel_phase, true);
            rows.push(extra(cells, "N/A".into(), (None, None)));
            rows_of.push(&total);
        }
        // The rows' warnings, numbered under the schedule and referenced from a last column.
        let mut notes = schedule::Notes::default();
        let refs: Vec<String> = rows_of
            .iter()
            .map(|row| notes.refs(schedule::warnings(row)))
            .collect();
        if !notes.is_empty() {
            for (row, refs) in rows.iter_mut().zip(refs) {
                row.cells.push(refs);
                row.marks.push(false);
            }
        }
        let mut headers = schedule_headers(panel_phase);
        if overload {
            headers.push(header("OVERLOAD (A)", &[]));
        }
        if outlets {
            headers.push(header("OUTLETS", &["Lighting", "Receptacle"]));
        }
        if !notes.is_empty() {
            headers.push(header("NOTES", &[]));
        }
        table(w, &caption, &headers, &rows);
        draw_notes(w, &notes);
        draw_motors(w, graph, &name, &loads);
    }
}

/// `notes` under the table just drawn, after a NOTES heading; nothing for none.
fn draw_notes(w: &mut Writer, notes: &schedule::Notes) {
    if notes.is_empty() {
        return;
    }
    w.heading("NOTES", true);
    for line in notes.lines() {
        w.heading(&line, false);
    }
    w.y += w.font;
}

/// A panel's motors, PEC 2017 1.3.2.1(E)(1) and (G)(2): type, horsepower, phases,
/// voltage, full-load and locked-rotor current, under the panel's schedule. "-" is a
/// value Table 4.30.14.5 does not give.
fn draw_motors(w: &mut Writer, graph: &Graph, name: &str, loads: &[(&Node, LoadRow)]) {
    let rows: Vec<Row> = loads
        .iter()
        .filter_map(|(node, row)| {
            let motor = schedule::motor_items(graph, node)?;
            Some(Row {
                cells: vec![
                    node.circuit_number.map(num).unwrap_or_default(),
                    row.load_description.clone(),
                    motor.motor_type.into(),
                    motor.horsepower.unwrap_or_else(|| "-".into()),
                    motor.phases.to_string(),
                    num(row.voltage),
                    num(motor.flc),
                    motor.lrc.map(num).unwrap_or_else(|| "-".into()),
                ],
                ..Row::default()
            })
        })
        .collect();
    if rows.is_empty() {
        return;
    }
    let caption = format!("MOTOR LOADS: {name}");
    w.heading(&caption, true);
    let headers = [
        "CKT NO.",
        "LOAD DESCRIPTION",
        "TYPE",
        "RATING (HP)",
        "PHASES",
        "VOLTAGE (V)",
        "FLC (A)",
        "LRC (A)",
    ]
    .map(|text| header(text, &[]));
    table(w, &caption, &headers, &rows);
}

// ---------------------------------------------------------------------------------------
// Voltage drop and short circuit computation sheets, as the app's tables show them

fn draw_voltage_drops(w: &mut Writer, input: &mut SheetSetInputs) {
    let graph = input.graph;
    let root_phase = graph
        .root()
        .and_then(|root| root.highest_unit_form.as_ref()?.phase.as_deref());
    let three_phase = is_three_phase(root_phase);
    let mut headers = vec![header("From NODE", &[]), header("To NODE", &[])];
    if three_phase {
        headers.extend([header("PHASE", &[]), header("VOLTAGE", &["(V)"])]);
    }
    headers.extend([
        header("CABLE", &["Sets", "Qty", "Size (mm²)"]),
        header("Z", &["(Ω/305m)"]),
        header("LENGTH", &["(m)"]),
        header("CURRENT", &["(A)"]),
        header("Actual Z", &["(Ω)"]),
        header("VOLTAGE DROP (V)", &["Per Segment", "At End Circuit"]),
        header("VOLTAGE AT RECEIVING END (V)", &[]),
        header("PERCENTAGE VOLTAGE DROP (%)", &[]),
    ]);
    let drops = std::mem::take(&mut input.voltage_drops);
    // 2.10.2.2(A) FPN No. 4, 2.15.1.2(A)(1) FPN No. 2 and the unknown totals, numbered
    // under the table and referenced from a last column.
    let mut notes = schedule::Notes::default();
    let mut rows: Vec<Row> = drops
        .iter()
        .filter_map(|drop| {
            let node = graph.get(&drop.id)?;
            let row = load_row(graph, node, input.rows);
            let mut cells = vec![drop.from_node_name.clone(), drop.to_node_name.clone()];
            let mut marks = vec![false, false];
            if three_phase {
                cells.extend([row.phase.clone(), num(row.voltage)]);
                marks.extend([false, false]);
            }
            let overridden = |value: Option<f64>| num::positive(value).is_some();
            for (cell, mark) in [
                (node.conductor_sets.map(num).unwrap_or_default(), false),
                (node.conductor_qty.map(num).unwrap_or_default(), false),
                (dash(Some(row.conductor_size)), false),
                (dash(drop.z), overridden(node.overrided_z)),
                (
                    drop.length.map(num).unwrap_or_default(),
                    overridden(node.overrided_length),
                ),
                (num(drop.current), false),
                (dash(drop.actual_z), false),
                (dash(drop.voltage_per_segment), false),
                (dash(drop.voltage_at_end_circuit), false),
                (dash(drop.voltage_at_receiving_end), false),
                (dash(drop.percent_voltage_drop), false),
            ] {
                cells.push(cell);
                marks.push(mark);
            }
            cells.push(notes.refs(drop.notes.iter().map(String::as_str)));
            marks.push(false);
            Some(Row {
                cells,
                marks,
                bold: false,
            })
        })
        .collect();
    if rows.is_empty() {
        return;
    }
    if notes.is_empty() {
        for row in &mut rows {
            row.cells.pop();
            row.marks.pop();
        }
    } else {
        headers.push(header("NOTES", &[]));
    }
    w.start("VOLTAGE DROP CALCULATION");
    w.heading("VOLTAGE DROP CALCULATION", true);
    table(w, "VOLTAGE DROP CALCULATION", &headers, &rows);
    draw_notes(w, &notes);
}

/// The short circuit table as the app shows it (PEC 2017 App. D Ex. D14, 1.10.1.9).
fn draw_short_circuits(w: &mut Writer, input: &mut SheetSetInputs) {
    let graph = input.graph;
    let faults = std::mem::take(&mut input.short_circuits);
    let rows: Vec<Row> = faults
        .iter()
        .filter_map(|fault| {
            let node = graph.get(&fault.id)?;
            let row = load_row(graph, node, input.rows);
            let overridden = |value: Option<f64>| num::positive(value).is_some();
            let conductor = node
                .overrided_conductor_size
                .filter(|v| *v > 0.0)
                .unwrap_or(row.conductor_size);
            let cells = vec![
                fault.from_node_name.clone(),
                fault.to_node_name.clone(),
                node.conductor_sets.map(num).unwrap_or_default(),
                cells::size(conductor).text(),
                node.conduit_type.clone().unwrap_or_default(),
                num(fault.length),
                impedance(Some(fault.conductor_z_ohm)),
                impedance(Some(fault.conductor_z_pu)),
                impedance(fault.motor_z_pu),
                impedance(fault.supply_z_pu),
                amperes(fault.supply_fault_current),
                amperes(fault.node_fault_current),
                required_ka(fault.supply_fault_current),
                num(fault.interrupting_rating_ka),
                status_label(fault.status).into(),
            ];
            let mut marks = vec![false; cells.len()];
            marks[3] = overridden(node.overrided_conductor_size);
            marks[5] = overridden(node.overrided_length);
            Some(Row {
                cells,
                marks,
                bold: false,
            })
        })
        .collect();
    if rows.is_empty() {
        return;
    }
    w.start("SHORT CIRCUIT CALCULATION");
    w.heading("SHORT CIRCUIT CALCULATION", true);
    table(
        w,
        "SHORT CIRCUIT CALCULATION",
        &[
            header("From NODE", &[]),
            header("To NODE", &[]),
            header("CABLE", &["Sets", "Size (mm²)", "Conduit", "Length (m)"]),
            header("CONDUCTOR Z", &["(Ω)", "(pu)"]),
            header("MOTOR Z", &["(pu)"]),
            header("AT BREAKER (SUPPLY BUS)", &["Z (pu)", "Isc (A)"]),
            header("AT END OF RUN", &["Isc (A)"]),
            header("kAIC", &["Required", "Rating"]),
            header("STATUS", &[]),
        ],
        &rows,
    );
}

/// PEC 2017 1.3.2.1(F)(5) "Protection coordination of overcurrent protective devices": the
/// pairs the PEC requires to be selectively coordinated, as the app's study lists them,
/// on a sheet of its own when the project has any.
fn draw_coordination(w: &mut Writer, input: &SheetSetInputs) {
    if input.coordination.is_empty() {
        return;
    }
    let device = |d: &Device| {
        format!(
            "{} ({} AT / {} AF)",
            d.name,
            d.at.map_or_else(|| "-".into(), num),
            d.af.map_or_else(|| "-".into(), num)
        )
    };
    let rows: Vec<Row> = input
        .coordination
        .iter()
        .map(|pair| Row {
            cells: vec![
                pair.section.into(),
                device(&pair.downstream),
                device(&pair.upstream),
                amperes(pair.available_fault_current),
                match &pair.status {
                    Status::Exempt => "Exempt: in series, nothing in parallel".into(),
                    Status::NotSelective => "Not selective: rated at or above supply side".into(),
                    Status::Documented { reference } => format!("Documented: {reference}"),
                    Status::NeedsDocumentation => "Needs documented selection".into(),
                },
            ],
            ..Row::default()
        })
        .collect();
    w.start("PROTECTION COORDINATION");
    w.heading("PROTECTION COORDINATION", true);
    w.heading(
        "Selective coordination required by PEC 2017 7.0.6.3, 7.1.4.3, 7.8.4.5, 6.45.1.27 and 7.0.2.1(B)(5)(b)(ii), selected and documented by the engineer; read each pair in the manufacturer's selectivity table at the available fault current.",
        false,
    );
    table(
        w,
        "PROTECTION COORDINATION",
        &[
            header("PEC", &[]),
            header("DEVICE", &[]),
            header("SUPPLY-SIDE DEVICE", &[]),
            header("AVAILABLE FAULT (A)", &[]),
            header("STATUS", &[]),
        ],
        &rows,
    );
}

/// PEC 2017 1.3.2.1(F)(6) arc-flash hazard analysis by IEEE Std 1584-2002 (its FPN No. 3),
/// with the PPE of Appendix H, then the 1.10.1.17(B) label of service equipment rated
/// 1200 A or more. No sheet without panels or for dwelling units (FPN No. 1).
fn draw_arc_flash(w: &mut Writer, input: &SheetSetInputs) {
    if input.arc_flash.is_empty() {
        return;
    }
    let dash = || "—".to_string();
    let rows: Vec<Row> = input
        .arc_flash
        .iter()
        .map(|row| {
            let class = match row.equipment {
                Equipment::Panel => "Panelboard",
                Equipment::Switchgear => "Switchboard",
            };
            let mut cells = vec![
                row.name.clone(),
                format!("{class}, {} mm gap", num(row.equipment.gap_mm())),
                num(row.voltage),
                amperes(row.bolted_fault_current),
                amperes(row.arcing_current),
                row.clearing_time.map_or_else(dash, num),
                num(row.working_distance_mm),
            ];
            cells.extend(match row.status {
                arc_flash::Status::Computed {
                    incident_energy,
                    boundary_mm,
                    category,
                } => {
                    vec![
                        format!("{:.2}", incident_energy),
                        num(boundary_mm.round()),
                        category.map_or_else(|| "Above 100 cal/cm²".into(), |c| c.to_string()),
                        arc_flash::ppe(category),
                    ]
                }
                other => vec![arc_flash_status_label(other).into(), dash(), dash(), dash()],
            });
            Row {
                cells,
                ..Row::default()
            }
        })
        .collect();
    w.start("ARC-FLASH HAZARD ANALYSIS");
    w.heading("ARC-FLASH HAZARD ANALYSIS", true);
    w.heading(
        "PEC 2017 1.3.2.1(F)(6), by the IEEE Std 1584-2002 empirical model (FPN No. 3): arc in a box, three-phase, 400Y/230 V solidly grounded, 230 V delta ungrounded; energy at the working distance, boundary at 1.2 cal/cm² (5.0 J/cm²); PPE by Appendix H. Clearing times are the engineer's, read from each device's trip curve at the arcing current and at 85 % of it, the longer of the two.",
        false,
    );
    table(
        w,
        "ARC-FLASH HAZARD ANALYSIS",
        &[
            header("EQUIPMENT", &[]),
            header("CLASS", &[]),
            header("VOLTAGE (V)", &[]),
            header("FAULT CURRENT", &["Bolted (A)", "Arcing (A)"]),
            header("CLEARING TIME (s)", &[]),
            header("WORKING DISTANCE (mm)", &[]),
            header("INCIDENT ENERGY (cal/cm²)", &[]),
            header("ARC-FLASH BOUNDARY (mm)", &[]),
            header("CATEGORY", &[]),
            header("MINIMUM PPE RATING AND CLOTHING", &[]),
        ],
        &rows,
    );
    let labels: Vec<Row> = input
        .arc_flash
        .iter()
        .filter(|row| row.service_label)
        .map(|row| Row {
            cells: vec![
                row.name.clone(),
                format!("{} V", num(row.voltage)),
                amperes(row.service_fault_current),
                row.clearing_time.map_or_else(dash, num),
                "____________".into(),
            ],
            ..Row::default()
        })
        .collect();
    if labels.is_empty() {
        return;
    }
    w.heading(
        "SERVICE EQUIPMENT LABEL, PEC 2017 1.10.1.17(B): service equipment rated 1200 A or more, permanent label per 1.10.1.21(B).",
        false,
    );
    table(
        w,
        "SERVICE EQUIPMENT LABEL",
        &[
            header("SERVICE EQUIPMENT", &[]),
            header("NOMINAL SYSTEM VOLTAGE", &[]),
            header("AVAILABLE FAULT CURRENT (A)", &[]),
            header("CLEARING TIME (s)", &[]),
            header("DATE LABEL APPLIED", &[]),
        ],
        &labels,
    );
}

fn arc_flash_status_label(status: arc_flash::Status) -> &'static str {
    match status {
        arc_flash::Status::Computed { .. } => "",
        arc_flash::Status::ClearingTimeNotSet => "Clearing time not set",
        arc_flash::Status::NoFaultCurrent => "No fault current: enter the source",
        // Outside IEEE 1584-2002's model is not an exemption: PEC 2017 1.3.2.1(F)(6)
        // requires the assessment and names no scope exceptions, so PPE stays the
        // engineer's to determine.
        arc_flash::Status::SinglePhase => {
            "Single-phase: outside the IEEE 1584-2002 model (three-phase); PPE by the engineer"
        }
        arc_flash::Status::Below240VUnder125Kva => {
            "Below 240 V, under 125 kVA: outside the IEEE 1584-2002 model; PPE by the engineer"
        }
        arc_flash::Status::OutsideRange => {
            "Fault outside IEEE 1584-2002's 0.7-106 kA model; PPE by the engineer"
        }
    }
}

// ---------------------------------------------------------------------------------------
// Riser diagram

/// A semicircle as two cubic quarter arcs, from `from` to `to` bulging by `bulge`
/// (perpendicular, in the direction of `normal`).
fn half_circle(from: [f64; 2], normal: [f64; 2], radius: f64, along: [f64; 2]) -> Vec<[f64; 2]> {
    let k = radius * 0.5523;
    let at = |a: f64, n: f64| {
        [
            from[0] + along[0] * a + normal[0] * n,
            from[1] + along[1] * a + normal[1] * n,
        ]
    };
    vec![
        at(0.0, 0.0),
        at(0.0, k),
        at(radius - k, radius),
        at(radius, radius),
        at(radius + k, radius),
        at(2.0 * radius, k),
        at(2.0 * radius, 0.0),
    ]
}

/// PEC 2017 Appendix A (PDF p. 971) panelboards with the top left at `at`, in layout px:
/// 1.14 main distribution, an empty rectangle marked "MDP"; 1.15 power, its lower right
/// half filled; 1.16 lighting, filled.
fn panel_symbol_ops(symbol: &str, [x, y]: [f64; 2], metrics: &Metrics) -> Vec<Op> {
    let (w, h) = (SYMBOL_WIDTH, SYMBOL_HEIGHT);
    match symbol {
        "LP" => vec![Op::Polygon(vec![
            [x, y],
            [x + w, y],
            [x + w, y + h],
            [x, y + h],
        ])],
        "PP" => vec![
            Op::Rect([x, y, w, h], 1.0),
            Op::Polygon(vec![[x, y + h], [x + w, y], [x + w, y + h]]),
        ],
        _ => vec![
            Op::Rect([x, y, w, h], 1.0),
            Op::Text {
                at: [x + (w - metrics.width("MDP", 7.0, true)) / 2.0, y + 8.5],
                size: 7.0,
                bold: true,
                text: "MDP".into(),
            },
        ],
    }
}

/// One tile's worth of riser elements, bucketed once (see `riser_tiles`) so a
/// diagram split over many sheets does not re-scan every element per tile.
#[derive(Default)]
struct RiserTile<'a> {
    wires: Vec<[f64; 4]>,
    breakers: Vec<&'a [f64; 2]>,
    ticks: Vec<&'a Tick>,
    boxes: Vec<&'a RiserBox>,
    labels: Vec<&'a RiserLabel>,
}

/// The inclusive tile index range on one axis whose rects intersect `[min, max]`
/// (the same inclusive test the per-element `within` used: an element ending exactly
/// on a tile boundary belongs to the tile after it too).
fn tile_axis_range(
    min: f64,
    max: f64,
    origin: f64,
    tile: f64,
    count: usize,
) -> Option<(usize, usize)> {
    if count == 0
        || tile.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater)
        || min.is_nan()
        || max.is_nan()
    {
        return None;
    }
    let start = ((min - origin) / tile).ceil() as i64 - 1;
    let end = ((max - origin) / tile).floor() as i64;
    if end < 0 || start >= count as i64 {
        return None;
    }
    let last = count as i64 - 1;
    Some((start.clamp(0, last) as usize, end.clamp(0, last) as usize))
}

/// A tiling of the riser layout: tile size and grid dimensions from `origin`.
struct TileGrid {
    origin: [f64; 2],
    tile: [f64; 2],
    columns: usize,
    rows: usize,
}

impl TileGrid {
    /// Calls `f` once per tile intersecting the box `(l, t, r, b)`.
    fn for_each(&self, l: f64, t: f64, r: f64, b: f64, f: &mut dyn FnMut(usize)) {
        let (Some((c0, c1)), Some((r0, r1))) = (
            tile_axis_range(
                l.min(r),
                l.max(r),
                self.origin[0],
                self.tile[0],
                self.columns,
            ),
            tile_axis_range(t.min(b), t.max(b), self.origin[1], self.tile[1], self.rows),
        ) else {
            return;
        };
        for row in r0..=r1 {
            for col in c0..=c1 {
                f(row * self.columns + col);
            }
        }
    }
}

/// Buckets every element into the tiles it intersects, in layout order per tile.
fn riser_tiles<'a>(
    layout: &'a RiserLayout,
    origin: [f64; 2],
    tile: [f64; 2],
    columns: usize,
    rows: usize,
) -> Vec<RiserTile<'a>> {
    let mut tiles: Vec<RiserTile<'a>> = (0..columns * rows).map(|_| RiserTile::default()).collect();
    let grid = TileGrid {
        origin,
        tile,
        columns,
        rows,
    };
    for wire in &layout.wires {
        for p in wire.windows(2) {
            let segment = [p[0][0], p[0][1], p[1][0], p[1][1]];
            grid.for_each(
                segment[0].min(segment[2]),
                segment[1].min(segment[3]),
                segment[0].max(segment[2]),
                segment[1].max(segment[3]),
                &mut |index| tiles[index].wires.push(segment),
            );
        }
    }
    for breaker in &layout.breakers {
        let [x, y] = *breaker;
        grid.for_each(x - 12.0, y, x + 12.0, y + BREAKER_HEIGHT, &mut |index| {
            tiles[index].breakers.push(breaker)
        });
    }
    for tick in &layout.ticks {
        grid.for_each(
            tick.x - 6.0,
            tick.y - 4.0,
            tick.x + 6.0,
            tick.y + tick.count * 5.0,
            &mut |index| tiles[index].ticks.push(tick),
        );
    }
    for b in &layout.boxes {
        grid.for_each(b.x, b.y, b.x + b.width, b.y + b.height, &mut |index| {
            tiles[index].boxes.push(b)
        });
    }
    for label in &layout.labels {
        let height = LINE * label.lines.len() as f64;
        grid.for_each(
            label.x,
            label.y - LINE,
            label.x + 240.0,
            label.y + height,
            &mut |index| tiles[index].labels.push(label),
        );
    }
    tiles
}

/// The riser in layout px: wires, Appendix A symbols and text, culled to `rect`
/// (one tile: the legend's single-element diagrams).
fn riser_ops(layout: &RiserLayout, metrics: &Metrics, rect: [f64; 4]) -> Vec<Op> {
    let tiles = riser_tiles(
        layout,
        [rect[0], rect[1]],
        [rect[2] - rect[0], rect[3] - rect[1]],
        1,
        1,
    );
    riser_tile_ops(layout, metrics, &tiles[0])
}

/// One tile's ops, from its bucketed elements. The singleton symbols (transformer,
/// meter, ground) ride along on every tile, clipped by the sheet group as before.
fn riser_tile_ops(layout: &RiserLayout, metrics: &Metrics, tile: &RiserTile) -> Vec<Op> {
    let mut ops = vec![];
    ops.push(Op::Lines(1.5, tile.wires.clone()));
    for breaker in &tile.breakers {
        let [x, y] = **breaker;
        // Appendix A 1.11: circuit breaker, terminals and the arc between.
        ops.push(Op::Circle([x, y, 2.5], true));
        ops.push(Op::Circle([x, y + BREAKER_HEIGHT, 2.5], true));
        ops.push(Op::Curve(
            half_circle([x, y], [1.0, 0.0], BREAKER_HEIGHT / 2.0, [0.0, 1.0]),
            1.5,
        ));
    }
    // Appendix A 1.37: one cross-line per wire.
    let ticks: Vec<[f64; 4]> = tile
        .ticks
        .iter()
        .flat_map(|t| {
            (0..t.count as usize).map(move |n| {
                let y = t.y + n as f64 * 5.0;
                [t.x - 5.0, y + 3.0, t.x + 5.0, y - 3.0]
            })
        })
        .collect();
    ops.push(Op::Lines(1.5, ticks));
    let text = |ops: &mut Vec<Op>, at: [f64; 2], size: f64, bold: bool, text: &str| {
        if !text.is_empty() {
            ops.push(Op::Text {
                at,
                size,
                bold,
                text: text.into(),
            });
        }
    };
    for b in &tile.boxes {
        // The box holds the panelboard's data; its Appendix A symbol leads the title.
        ops.push(Op::Rect([b.x, b.y, b.width, b.height], 1.5));
        let mut indent = 0.0;
        if let Some(symbol) = b.symbol {
            ops.extend(panel_symbol_ops(symbol, [b.x + 12.0, b.y + 14.0], metrics));
            indent = SYMBOL_WIDTH + 6.0;
        }
        text(
            &mut ops,
            [b.x + 12.0 + indent, b.y + 12.0 + LINE - 4.0],
            12.0,
            true,
            &b.title,
        );
        for (i, line) in b.lines.iter().enumerate() {
            text(
                &mut ops,
                [b.x + 12.0, b.y + 12.0 + LINE * (i as f64 + 2.0) - 4.0],
                12.0,
                false,
                line,
            );
        }
    }
    for label in &tile.labels {
        for (i, line) in label.lines.iter().enumerate() {
            text(
                &mut ops,
                [label.x, label.y + LINE * i as f64],
                11.0,
                false,
                line,
            );
        }
    }
    if let Some([tx, ty]) = layout.transformer {
        // Appendix A 3.1: transformer with two separate windings.
        ops.push(Op::Lines(
            1.5,
            vec![
                [tx, ty, tx, ty + 11.0],
                [tx, ty + 29.0, tx, ty + TRANSFORMER_HEIGHT],
            ],
        ));
        for (y, up) in [(ty + 16.0, -1.0), (ty + 24.0, 1.0)] {
            for start in [tx - 15.0, tx - 5.0, tx + 5.0] {
                ops.push(Op::Curve(
                    half_circle([start, y], [0.0, up], 5.0, [1.0, 0.0]),
                    1.5,
                ));
            }
        }
    }
    if let Some([mx, my]) = layout.meter {
        // Appendix A 1.7: kilowatt-hour meter.
        ops.push(Op::Circle([mx, my, 9.0], false));
        let width = metrics.width("M", 10.0, true);
        text(&mut ops, [mx - width / 2.0, my + 4.0], 10.0, true, "M");
    }
    if let Some([gx, gy]) = layout.ground {
        // Appendix A 1.3: earth ground.
        ops.push(Op::Lines(
            1.5,
            vec![
                [gx + 12.0, gy, gx + 12.0, gy + 14.0],
                [gx + 2.0, gy + 14.0, gx + 22.0, gy + 14.0],
                [gx + 6.0, gy + 18.0, gx + 18.0, gy + 18.0],
                [gx + 10.0, gy + 22.0, gx + 14.0, gy + 22.0],
            ],
        ));
    }
    ops
}

/// The riser diagram (PEC 2017 1.3.2.1(G)). A diagram too large for one sheet at a
/// readable size is split across sheets, each showing its part.
fn draw_riser(w: &mut Writer, layout: &RiserLayout) {
    if layout.boxes.is_empty() {
        return;
    }
    let area = [
        w.left(),
        w.top(),
        w.right() - w.left(),
        w.height - BORDER - TITLE_BLOCK_HEIGHT - GAP - w.top(),
    ];
    let fit = (area[2] / layout.width).min(area[3] / layout.height);
    let scale = fit.clamp(RISER_MIN_SCALE, RISER_MAX_SCALE);
    let columns = ((layout.width * scale) / area[2] - 1e-9).ceil().max(1.0) as usize;
    let rows = ((layout.height * scale) / area[3] - 1e-9).ceil().max(1.0) as usize;
    let count = columns * rows;
    let tile = [area[2] / scale, area[3] / scale];
    // Bucketed once for the whole tiling: re-scanning every element per tile would
    // cost a full diagram pass per sheet.
    let tiles = riser_tiles(layout, [0.0, 0.0], tile, columns, rows);
    // A diagram that fits one sheet sits in its middle.
    let offset = [
        if columns == 1 {
            (area[2] - layout.width * scale) / 2.0
        } else {
            0.0
        },
        if rows == 1 {
            (area[3] - layout.height * scale) / 2.0
        } else {
            0.0
        },
    ];
    for r in 0..rows {
        for c in 0..columns {
            let n = r * columns + c + 1;
            w.start(&if count > 1 {
                format!("RISER DIAGRAM ({n} OF {count})")
            } else {
                "RISER DIAGRAM".into()
            });
            let (left, top) = (c as f64 * tile[0], r as f64 * tile[1]);
            let ops = riser_tile_ops(layout, &w.metrics, &tiles[r * columns + c]);
            w.ops().push(Op::Group {
                clip: area,
                transform: [
                    scale,
                    0.0,
                    0.0,
                    scale,
                    area[0] + offset[0] - left * scale,
                    area[1] + offset[1] - top * scale,
                ],
                ops,
            });
        }
    }
}

// ---------------------------------------------------------------------------------------
// Legend and general notes, PEC 2017 1.3.2.1(B) and (C)

/// Legend scale, mm per layout px.
const LEGEND_SCALE: f64 = 0.3;

/// The Appendix A symbols the riser draws, each by its item name (rendered PDF pp. 971-973),
/// then the general notes heda has the data for.
fn draw_legend_and_notes(w: &mut Writer, input: &SheetSetInputs, riser: &RiserLayout) {
    if riser.boxes.is_empty() {
        return;
    }
    w.start("LEGEND AND GENERAL NOTES");
    w.heading("LEGEND", true);
    let symbol = |used: bool, name: &str, ops: Vec<Op>| used.then(|| (name.to_string(), ops));
    let wire = |layout: RiserLayout| riser_ops(&layout, &w.metrics, [-1e9, -1e9, 1e9, 1e9]);
    let panel = |kind: &str| riser.boxes.iter().any(|b| b.symbol == Some(kind));
    let items: Vec<(String, Vec<Op>)> = [
        symbol(
            riser.ground.is_some(),
            "1.3 Ground (Earth)",
            wire(RiserLayout {
                ground: Some([18.0, 6.0]),
                ..RiserLayout::default()
            }),
        ),
        symbol(
            riser.meter.is_some(),
            "1.7 Kilowatt-Hour Meter",
            wire(RiserLayout {
                wires: vec![vec![[30.0, 2.0], [30.0, 38.0]]],
                meter: Some([30.0, 20.0]),
                ..RiserLayout::default()
            }),
        ),
        symbol(
            true,
            "1.11 Circuit Breaker",
            wire(RiserLayout {
                wires: vec![
                    vec![[30.0, 0.0], [30.0, 9.0]],
                    vec![[30.0, 31.0], [30.0, 40.0]],
                ],
                breakers: vec![[30.0, 9.0]],
                ..RiserLayout::default()
            }),
        ),
        symbol(
            panel("MDP"),
            "1.14 Main Distribution Panelboard (MDP)",
            panel_symbol_ops("MDP", [18.0, 14.0], &w.metrics),
        ),
        symbol(
            panel("PP"),
            "1.15 Power Panelboard (PP)",
            panel_symbol_ops("PP", [18.0, 14.0], &w.metrics),
        ),
        symbol(
            panel("LP"),
            "1.16 Lighting Panelboard (LP)",
            panel_symbol_ops("LP", [18.0, 14.0], &w.metrics),
        ),
        symbol(
            !riser.ticks.is_empty(),
            "1.37 Wiring Symbols (cross-lines indicate number of wires)",
            wire(RiserLayout {
                wires: vec![vec![[30.0, 0.0], [30.0, 40.0]]],
                ticks: vec![Tick {
                    x: 30.0,
                    y: 15.0,
                    count: 3.0,
                }],
                ..RiserLayout::default()
            }),
        ),
        symbol(
            riser.transformer.is_some(),
            "3.1 Transformer with Two Separate Windings",
            wire(RiserLayout {
                transformer: Some([30.0, 0.0]),
                ..RiserLayout::default()
            }),
        ),
    ]
    .into_iter()
    .flatten()
    .collect();
    let row = 44.0 * LEGEND_SCALE;
    for (name, ops) in items {
        w.fit(row);
        let (left, top) = (w.left(), w.y + w.font);
        w.ops().push(Op::Group {
            clip: [left, top, 60.0 * LEGEND_SCALE, row],
            transform: [LEGEND_SCALE, 0.0, 0.0, LEGEND_SCALE, left, top],
            ops,
        });
        let font = w.font;
        w.text(
            left + 25.0,
            top + row / 2.0 + font * 0.35,
            &name,
            font,
            false,
            Align::Left,
        );
        w.y = top + row;
    }
    w.y += w.font;
    w.heading("GENERAL NOTES", true);
    for line in general_notes(input) {
        w.heading(&line, false);
    }
}

/// PEC 2017 1.3.2.1(C) general notes, the items heda has the data for: (1) the service,
/// (2) the wiring, (4) grounding and (5) the main disconnecting means. (2)(c)-(d) fire
/// alarm and signaling, (3) special equipment and (6) clearances and mounting heights are
/// the engineer's to add.
fn general_notes(input: &SheetSetInputs) -> Vec<String> {
    let graph = input.graph;
    let Some(root) = graph.root() else {
        return vec![];
    };
    let form = root.highest_unit_form.as_ref();
    let phase = form.and_then(|f| f.phase.as_deref());
    let service = match phase {
        Some(phases::THREE_PHASE_WYE) => {
            "three-phase, 4-wire plus equipment grounding conductor, 400Y/230 V"
        }
        Some(phases::THREE_PHASE_DELTA) => {
            "three-phase, 3-wire plus equipment grounding conductor, 230 V"
        }
        _ => "single-phase, 2-wire plus equipment grounding conductor, 230 V",
    };
    let source = form
        .and_then(|f| f.distribution_unit.clone())
        .unwrap_or_else(|| "supply".into());
    let mains: Vec<&Node> = graph
        .children(&root.id)
        .filter(|n| n.node_type == "panel")
        .collect();
    let all = graph.preorder(root);
    let wiring = |nodes: &[&Node]| {
        let mut kinds: Vec<String> = vec![];
        let mut seen: HashSet<String> = HashSet::new();
        for node in nodes {
            let kind = match (
                node.conductor_insulation.as_deref(),
                node.conduit_type.as_deref(),
            ) {
                (Some(wire), Some(conduit)) => format!("{wire} in {conduit} conduit"),
                (Some(wire), None) => wire.to_string(),
                (None, Some(conduit)) => format!("{conduit} conduit"),
                (None, None) => continue,
            };
            if !seen.contains(&kind) {
                seen.insert(kind.clone());
                kinds.push(kind);
            }
        }
        if kinds.is_empty() {
            "not specified".to_string()
        } else {
            kinds.join("; ")
        }
    };
    let main_ids: HashSet<&str> = mains.iter().map(|m| m.id.as_str()).collect();
    let feeders: Vec<&Node> = all
        .iter()
        .copied()
        .filter(|n| n.node_type == "panel" && !main_ids.contains(n.id.as_str()))
        .collect();
    let branches: Vec<&Node> = all
        .iter()
        .copied()
        .filter(|n| n.node_type == "load")
        .collect();
    let mut rows = LoadMemo::default();
    let disconnects: Vec<String> = mains
        .iter()
        .map(|main| {
            let row = load_row(graph, main, &mut rows);
            let name = main.schedule_name().unwrap_or_else(|| "Main".into());
            let pole = doc_value(input.docs, &main.id, "pole")
                .map(|p| format!(", {p}P"))
                .unwrap_or_default();
            format!(
                "{name}, circuit breaker {} AT / {} AF{pole}",
                cells::trip(row.at).text(),
                cells::frame(row.ampere_frames).text()
            )
        })
        .collect();
    let mut notes = vec![
        format!("(1) Nature of electrical service: {service}, 60 Hz, from the {source}."),
        "(2) Type of wiring:".into(),
        format!("a. Service entrance: {}.", wiring(&mains)),
        format!("b. Feeders and sub-feeders: {}.", wiring(&feeders)),
        format!("c. Branch circuits: {}.", wiring(&branches)),
    ];
    if notes.iter().any(|note| note.contains("PVC")) {
        notes.push(format!("d. {}", schedule::PVC_CAVEAT));
    }
    notes.extend([
        "(4) System grounding: grounding electrode conductor by Table 2.50.3.17 at the service, and an equipment grounding conductor in every circuit by Table 2.50.6.13, as on the riser diagram and the schedules.".into(),
        format!(
            "(5) Main disconnecting means: {}. Overcurrent protection and branch circuit wiring as on the schedules of loads.",
            if disconnects.is_empty() { "none".into() } else { disconnects.join("; ") }
        ),
        schedule::NOT_COVERED.into(),
    ]);
    notes
}

// ---------------------------------------------------------------------------------------
// Title block

/// The title block's six cells: their width shares and captions
/// (PEC 2017 1.3.2.2 (A)–(F)).
const TITLE_SHARES: [f64; 6] = [0.22, 0.2, 0.18, 0.24, 0.09, 0.07];
const TITLE_CAPTIONS: [&str; 6] = [
    "PROJECT AND LOCATION",
    "OWNER",
    "SHEET TITLE",
    "PROFESSIONAL ELECTRICAL ENGINEER",
    "SCALE / DATE",
    "SHEET NO.",
];

/// The sheet-invariant title-block texts, wrapped once for the whole build: every
/// sheet carries the same project, owner, engineer and date, and re-wrapping them
/// per sheet would cost a full wrap of each field per sheet for the same first
/// lines. Cells 2 (sheet title) and 5 (sheet number) vary per sheet and stay unset.
fn title_block_wraps(
    w: &Writer,
    input: &SheetSetInputs,
) -> [Option<(Vec<String>, Vec<String>)>; 6] {
    let block = &input.title_block;
    let field = |value: &Option<String>| value.clone().unwrap_or_default();
    let width = w.width - BORDER * 2.0;
    let small = w.width < 500.0;
    let value = if small { 2.2 } else { 3.4 };
    let wrap_cell = |share: f64, big: &str, rest: &[String]| {
        let inner = width * share - 4.0;
        (
            w.metrics.wrap(big, inner, value * 1.2, true),
            rest.iter()
                .flat_map(|line| w.metrics.wrap(line, inner, value, false))
                .collect(),
        )
    };
    let mut wraps: [Option<(Vec<String>, Vec<String>)>; 6] = std::array::from_fn(|_| None);
    wraps[0] = Some(wrap_cell(
        TITLE_SHARES[0],
        &input.project_name,
        &[field(&block.location)],
    ));
    wraps[1] = Some(wrap_cell(
        TITLE_SHARES[1],
        &field(&block.owner_name),
        &[
            field(&block.owner_address),
            String::new(),
            "Signature: ______________________".into(),
        ],
    ));
    wraps[3] = Some(wrap_cell(
        TITLE_SHARES[3],
        &field(&block.engineer_name),
        &[
            format!(
                "PRC License No.: {}   Valid until: {}",
                field(&block.prc_license_number),
                field(&block.prc_license_validity)
            ),
            format!(
                "PTR No.: {}   TIN: {}",
                field(&block.ptr_number),
                field(&block.tin)
            ),
            "Signature and seal: ______________________".into(),
        ],
    ));
    // NTS: the sheets hold schedules and a one-line diagram, nothing drawn to a scale.
    // PEC 2017 1.3.1.3 asks a graphic scale on each drawing sheet, and its FPN says it
    // "denotes nominal or average plan scale"; heda draws no plan, so it shows none and
    // says NTS (heda's reading: the clause names no exception).
    wraps[4] = Some(wrap_cell(
        TITLE_SHARES[4],
        "NTS",
        std::slice::from_ref(&input.date),
    ));
    wraps
}

/// PEC 2017 1.3.2.2 (A)–(F), in a 40 mm strip across the bottom of the sheet.
fn title_block_ops(
    w: &Writer,
    title: &str,
    number: usize,
    count: usize,
    wraps: &[Option<(Vec<String>, Vec<String>)>; 6],
) -> Vec<Op> {
    let x = BORDER;
    let y = w.height - BORDER - TITLE_BLOCK_HEIGHT;
    let width = w.width - BORDER * 2.0;
    let small = w.width < 500.0;
    let label = if small { 1.6 } else { 2.4 };
    let value = if small { 2.2 } else { 3.4 };
    // The cells' texts: the invariant ones pre-wrapped (`wraps`), the sheet title
    // and number wrapped here from their short per-sheet strings.
    let mut ops = vec![Op::Rect([x, y, width, TITLE_BLOCK_HEIGHT], 0.35)];
    let mut lines = vec![];
    let mut left = x;
    let text = |ops: &mut Vec<Op>, at: [f64; 2], size: f64, bold: bool, text: &str| {
        if !text.is_empty() {
            ops.push(Op::Text {
                at,
                size,
                bold,
                text: text.into(),
            });
        }
    };
    for (index, (&share, caption)) in TITLE_SHARES.iter().zip(TITLE_CAPTIONS).enumerate() {
        let cell_width = width * share;
        if left > x {
            lines.push([left, y, left, y + TITLE_BLOCK_HEIGHT]);
        }
        let pad = 2.0;
        let inner = cell_width - pad * 2.0;
        text(
            &mut ops,
            [left + pad, y + pad + label],
            label,
            true,
            caption,
        );
        let mut line_y = y + pad + label + value * 2.0;
        let owned_big: Vec<String>;
        let owned_rest: Vec<String>;
        let (big_lines, rest_lines): (&[String], &[String]) = match &wraps[index] {
            Some((big, rest)) => (big, rest),
            None => {
                let (big_text, rest_texts) = if index == 2 {
                    (title.to_string(), Vec::new())
                } else {
                    (format!("E-{number}"), vec![format!("{number} of {count}")])
                };
                owned_big = w.metrics.wrap(&big_text, inner, value * 1.2, true);
                owned_rest = rest_texts
                    .iter()
                    .flat_map(|line| w.metrics.wrap(line, inner, value, false))
                    .collect();
                (&owned_big, &owned_rest)
            }
        };
        // The name wraps down to the cell's bottom, as the lines under it do: never cut short.
        for line in big_lines {
            if line_y > y + TITLE_BLOCK_HEIGHT - pad {
                break;
            }
            text(&mut ops, [left + pad, line_y], value * 1.2, true, line);
            line_y += value * 1.7;
        }
        for line in rest_lines {
            if line_y > y + TITLE_BLOCK_HEIGHT - pad {
                break;
            }
            text(&mut ops, [left + pad, line_y], value, false, line);
            line_y += value * 1.5;
        }
        left += cell_width;
    }
    ops.push(Op::Lines(0.35, lines));
    ops
}

// ---------------------------------------------------------------------------------------
// Rendering with krilla

struct Fonts {
    regular: Font,
    bold: Font,
    metrics: Metrics,
}

fn render(surface: &mut krilla::surface::Surface, ops: &[Op], fonts: &Fonts) {
    let stroke = |width: f64| Stroke {
        width: width as f32,
        ..Stroke::default()
    };
    for op in ops {
        match op {
            Op::Lines(width, lines) => {
                let mut path = PathBuilder::new();
                for [x1, y1, x2, y2] in lines {
                    path.move_to(*x1 as f32, *y1 as f32);
                    path.line_to(*x2 as f32, *y2 as f32);
                }
                if let Some(path) = path.finish() {
                    surface.set_fill(None);
                    surface.set_stroke(Some(stroke(*width)));
                    surface.draw_path(&path);
                }
            }
            Op::Rect([x, y, w, h], width) => {
                let mut path = PathBuilder::new();
                path.move_to(*x as f32, *y as f32);
                path.line_to((x + w) as f32, *y as f32);
                path.line_to((x + w) as f32, (y + h) as f32);
                path.line_to(*x as f32, (y + h) as f32);
                path.close();
                if let Some(path) = path.finish() {
                    surface.set_fill(None);
                    surface.set_stroke(Some(stroke(*width)));
                    surface.draw_path(&path);
                }
            }
            Op::Curve(points, width) => {
                let mut path = PathBuilder::new();
                path.move_to(points[0][0] as f32, points[0][1] as f32);
                for c in points[1..].chunks(3) {
                    if let [a, b, end] = c {
                        path.cubic_to(
                            a[0] as f32,
                            a[1] as f32,
                            b[0] as f32,
                            b[1] as f32,
                            end[0] as f32,
                            end[1] as f32,
                        );
                    }
                }
                if let Some(path) = path.finish() {
                    surface.set_fill(None);
                    surface.set_stroke(Some(stroke(*width)));
                    surface.draw_path(&path);
                }
            }
            Op::Polygon(points) => {
                let mut path = PathBuilder::new();
                path.move_to(points[0][0] as f32, points[0][1] as f32);
                for [x, y] in &points[1..] {
                    path.line_to(*x as f32, *y as f32);
                }
                path.close();
                if let Some(path) = path.finish() {
                    surface.set_stroke(None);
                    surface.set_fill(Some(Fill::default()));
                    surface.draw_path(&path);
                }
            }
            Op::Circle([cx, cy, r], filled) => {
                let k = r * 0.5523;
                let p = |x: f64, y: f64| ((cx + x) as f32, (cy + y) as f32);
                let mut path = PathBuilder::new();
                let (sx, sy) = p(*r, 0.0);
                path.move_to(sx, sy);
                for [(ax, ay), (bx, by), (ex, ey)] in [
                    [p(*r, k), p(k, *r), p(0.0, *r)],
                    [p(-k, *r), p(-r, k), p(-r, 0.0)],
                    [p(-r, -k), p(-k, -r), p(0.0, -r)],
                    [p(k, -r), p(*r, -k), p(*r, 0.0)],
                ] {
                    path.cubic_to(ax, ay, bx, by, ex, ey);
                }
                path.close();
                if let Some(path) = path.finish() {
                    if *filled {
                        surface.set_stroke(None);
                        surface.set_fill(Some(Fill::default()));
                    } else {
                        surface.set_fill(None);
                        surface.set_stroke(Some(stroke(1.5)));
                    }
                    surface.draw_path(&path);
                }
            }
            Op::Text {
                at,
                size,
                bold,
                text,
            } => {
                surface.set_stroke(None);
                surface.set_fill(Some(Fill::default()));
                let font = if *bold { &fonts.bold } else { &fonts.regular };
                surface.draw_glyphs(
                    Point::from_xy(at[0] as f32, at[1] as f32),
                    &fonts.metrics.krilla_glyphs(text, *bold),
                    font.clone(),
                    text,
                    *size as f32,
                    false,
                );
            }
            Op::Group {
                clip,
                transform,
                ops,
            } => {
                let [x, y, w, h] = *clip;
                let mut path = PathBuilder::new();
                path.move_to(x as f32, y as f32);
                path.line_to((x + w) as f32, y as f32);
                path.line_to((x + w) as f32, (y + h) as f32);
                path.line_to(x as f32, (y + h) as f32);
                path.close();
                let Some(path) = path.finish() else { continue };
                surface.push_clip_path(&path, &Default::default());
                let [a, b, c, d, e, f] = transform.map(|v| v as f32);
                surface.push_transform(&Transform::from_row(a, b, c, d, e, f));
                render(surface, ops, fonts);
                surface.pop();
                surface.pop();
            }
        }
    }
}

/// Lays out every sheet, the title blocks and frames included.
fn lay_out(mut input: SheetSetInputs) -> (Writer, SheetSetInputs) {
    let (width, height) = sheet_size(input.title_block.sheet_size.as_deref());
    let mut w = Writer {
        width,
        height,
        font: if width < 500.0 { 1.8 } else { 2.4 },
        sheets: Vec::new(),
        y: 0.0,
        metrics: Metrics::new(),
    };
    let riser = std::mem::take(&mut input.riser);
    draw_legend_and_notes(&mut w, &input, &riser);
    draw_riser(&mut w, &riser);
    draw_schedules(&mut w, &mut input);
    draw_voltage_drops(&mut w, &mut input);
    draw_short_circuits(&mut w, &mut input);
    draw_coordination(&mut w, &input);
    draw_arc_flash(&mut w, &input);

    let count = w.sheets.len();
    let wraps = title_block_wraps(&w, &input);
    let frames: Vec<Vec<Op>> = w
        .sheets
        .iter()
        .enumerate()
        .map(|(i, sheet)| {
            let mut frame = vec![Op::Rect(
                [BORDER, BORDER, width - BORDER * 2.0, height - BORDER * 2.0],
                0.5,
            )];
            if sheet.marked {
                frame.push(Op::Text {
                    at: [w.left(), w.bottom() + w.font * 1.5],
                    size: w.font,
                    bold: false,
                    text: OVERRIDE_NOTE.into(),
                });
            }
            frame.extend(title_block_ops(&w, &sheet.title, i + 1, count, &wraps));
            frame
        })
        .collect();
    for (sheet, frame) in w.sheets.iter_mut().zip(frames) {
        sheet.ops.extend(frame);
    }
    (w, input)
}

/// Each sheet's title and every text on it, in drawing order: what the tests read.
pub fn sheet_texts(input: SheetSetInputs) -> Vec<(String, Vec<String>)> {
    fn collect(ops: &[Op], texts: &mut Vec<String>) {
        for op in ops {
            match op {
                Op::Text { text, .. } => texts.push(text.clone()),
                Op::Group { ops, .. } => collect(ops, texts),
                _ => {}
            }
        }
    }
    let (w, _) = lay_out(input);
    w.sheets
        .iter()
        .map(|sheet| {
            let mut texts = vec![];
            collect(&sheet.ops, &mut texts);
            (sheet.title.clone(), texts)
        })
        .collect()
}

/// The sheet set PDF.
pub fn build(input: SheetSetInputs) -> Result<Vec<u8>, String> {
    let (w, input) = lay_out(input);
    let fonts = Fonts {
        regular: Font::new(REGULAR.into(), 0).ok_or("the bundled font did not load")?,
        bold: Font::new(BOLD.into(), 0).ok_or("the bundled font did not load")?,
        metrics: Metrics::new(),
    };
    let mut document = Document::new();
    document.set_metadata(
        Metadata::new()
            .title(format!("{} sheet set", input.project_name))
            .creator("heda".into()),
    );
    let page_size =
        PageSettings::from_wh((w.width * PT_PER_MM) as f32, (w.height * PT_PER_MM) as f32)
            .ok_or("invalid sheet size")?;
    for sheet in &w.sheets {
        let mut page = document.start_page_with(page_size.clone());
        let mut surface = page.surface();
        // Everything is laid out in mm.
        surface.push_transform(&Transform::from_scale(PT_PER_MM as f32, PT_PER_MM as f32));
        render(&mut surface, &sheet.ops, &fonts);
        surface.pop();
        surface.finish();
        page.finish();
    }
    document.finish().map_err(|error| format!("{error:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A note longer than the sheet is wide breaks between words, every line inside the
    /// border (A3, the narrowest sheet, PEC 2017 1.3.1.1(C)).
    #[test]
    fn a_long_note_wraps_to_the_sheet_width() {
        let (width, height) = sheet_size(Some("A3"));
        let mut w = Writer {
            width,
            height,
            font: 1.8,
            sheets: Vec::new(),
            y: 0.0,
            metrics: Metrics::new(),
        };
        w.start("NOTES");
        let note =
            "1. No conductor of Table 3.10.2.6(B)(16) carries this load on one set. ".repeat(8);
        w.heading(note.trim_end(), false);
        let lines: Vec<String> = w.sheets[0]
            .ops
            .iter()
            .filter_map(|op| match op {
                Op::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect();
        assert!(lines.len() > 1, "{lines:?}");
        let room = w.right() - w.left();
        for line in &lines {
            assert!(w.metrics.width(line, w.font, false) <= room, "{line}");
        }
        assert_eq!(lines.join(" "), note.trim_end());
    }

    #[test]
    fn riser_tiles_bucket_by_the_same_inclusive_bounds_as_within() {
        let boxed = |id: &str, x: f64| RiserBox {
            id: id.into(),
            x,
            y: 0.0,
            width: 10.0,
            height: 10.0,
            title: id.into(),
            lines: vec![],
            symbol: None,
        };
        let layout = RiserLayout {
            wires: vec![vec![[0.0, 0.0], [250.0, 0.0]]],
            boxes: vec![
                boxed("edge-right", 90.0),
                boxed("on-boundary", 100.0),
                boxed("past-boundary", 101.0),
                boxed("far", 250.0),
            ],
            ..RiserLayout::default()
        };
        let tiles = riser_tiles(&layout, [0.0, 0.0], [100.0, 100.0], 3, 1);
        fn ids<'a>(tile: &RiserTile<'a>) -> Vec<&'a str> {
            tile.boxes.iter().map(|b| b.id.as_str()).collect()
        }
        // A box ending or starting exactly on a boundary belongs to both tiles,
        // exactly as the old inclusive `within` cull had it.
        assert_eq!(ids(&tiles[0]), ["edge-right", "on-boundary"]);
        assert_eq!(
            ids(&tiles[1]),
            ["edge-right", "on-boundary", "past-boundary"]
        );
        assert_eq!(ids(&tiles[2]), ["far"]);
        assert!(tiles.iter().all(|tile| tile.wires.len() == 1));
    }
}
