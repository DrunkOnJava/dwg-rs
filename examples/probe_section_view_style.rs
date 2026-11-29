//! Does the derived ACDBSECTIONVIEWSTYLE field list close on every corpus
//! record, and do its values equal AutoCAD's DXF export?
//!
//! ODA spec v5.4.1 prints no layout for `ACDBSECTIONVIEWSTYLE`;
//! `src/objects/acad_section_view_style.rs` was derived from AutoCAD's DWG and
//! DXF output (`CLEANROOM.md`, `ARCHITECTURE.md` §7d.4 and §7bw, #409). For
//! every `ACDBSECTIONVIEWSTYLE` of every drawing under the corpus directory
//! this reports whether the decoder closed exactly on the record's data-stream
//! boundary (from R2007 with the string stream exhausted) and compares every
//! decoded field against the paired DXF record of the same handle (group 5):
//!
//! - `AcDbModelDocViewStyle`: 70 (`unknown_head`), 3 (`name`), 290
//!   (`model_doc_flag`), and on R2018 300 (`name_alias`) and 90
//!   (`r2018_unknown`);
//! - `AcDbSectionViewStyle`: 70 (`section_version`), 90 (`flags`), and every
//!   non-handle, non-block-marker group of blocks `71 = 1..=4` — identifier,
//!   arrows, cutting plane, end lines (including `end_line_middle_size`), view
//!   label, and the hatch block (`hatch_color`, `hatch_background_color`,
//!   `hatch_pattern_name`, `hatch_scale`, `hatch_transparency`, `hatch_flag_a`,
//!   `hatch_flag_b`, `hatch_angle_count`, and all `hatch_angles`).
//!
//! On R2000 AutoCAD's DXF exports omit the group 62 colours, which are counted
//! as omitted; on R2004 to R2018 every colour is present and compared. R14 and
//! the drawings without a DXF twin are checked against their boundary alone.
//!
//! ```sh
//! python3 -I tools/corpus/fetch.py --dest ../dwg-corpus
//! cargo run --release --example probe_section_view_style -- ../dwg-corpus
//! ```
//!
//! Exit status is non-zero when a record errors or is unhandled, a value or
//! group count differs, a twin lacks the record, or no value was compared at
//! all.

#[path = "support/twin.rs"]
mod twin;

use dwg::entities::DecodedEntity;
use dwg::objects::acad_section_view_style::AcadSectionViewStyle;
use dwg::objects::color::ObjectColor;
use std::process::ExitCode;
use twin::{Group, Probe, Record, Tally};

fn aci(c: &ObjectColor) -> i64 {
    match c.method() {
        0xC0 => 256,
        0xC1 => 0,
        0xC3 => i64::from(c.payload() & 0xFF),
        0xC8 => 257,
        _ => i64::from(c.index),
    }
}

fn subclass<'a>(rec: &'a Record, marker: &str) -> &'a [Group] {
    let Some(start) = rec
        .groups
        .iter()
        .position(|g| g.code == 100 && g.value.trim() == marker)
    else {
        return &[];
    };
    let rest = &rec.groups[start + 1..];
    let end = rest
        .iter()
        .position(|g| g.code == 100)
        .unwrap_or(rest.len());
    &rest[..end]
}

fn fail(t: &mut Tally, what: &str, detail: String) {
    t.compared += 1;
    t.differ += 1;
    println!("    {what}: {detail}");
}

struct GroupCursor<'a> {
    groups: Vec<&'a Group>,
    pos: usize,
}

impl<'a> GroupCursor<'a> {
    fn new(groups: Vec<&'a Group>) -> Self {
        Self { groups, pos: 0 }
    }

    fn has_more(&self) -> bool {
        self.pos < self.groups.len()
    }

    fn peek(&self) -> Option<&'a Group> {
        self.groups.get(self.pos).copied()
    }

    fn take(&mut self, code: u16) -> Option<&'a Group> {
        let g = self.peek()?;
        if g.code == code {
            self.pos += 1;
            Some(g)
        } else {
            None
        }
    }

    fn int(&mut self, t: &mut Tally, name: &str, code: u16, ours: i64) {
        match self.take(code) {
            Some(g) => match g.int() {
                Some(v) => t.int(name, ours, Some(v)),
                None => fail(
                    t,
                    name,
                    format!("group {code} value {:?} is not an int", g.value),
                ),
            },
            None => {
                let got = self.peek().map(|g| g.code);
                fail(t, name, format!("expected DXF group {code}, found {got:?}"));
            }
        }
    }

    fn opt_color(&mut self, t: &mut Tally, name: &str, ours: &ObjectColor) {
        match self.take(62) {
            Some(g) => match g.int() {
                Some(v) => t.int(name, aci(ours), Some(v)),
                None => fail(
                    t,
                    name,
                    format!("group 62 value {:?} is not an int", g.value),
                ),
            },
            None => t.omitted += 1,
        }
    }

    fn real(&mut self, t: &mut Tally, name: &str, code: u16, ours: f64) {
        match self.take(code) {
            Some(g) => match g.real() {
                Some(v) => t.real(name, ours, Some(v)),
                None => fail(
                    t,
                    name,
                    format!("group {code} value {:?} is not a real", g.value),
                ),
            },
            None => {
                let got = self.peek().map(|g| g.code);
                fail(t, name, format!("expected DXF group {code}, found {got:?}"));
            }
        }
    }

    fn text(&mut self, t: &mut Tally, name: &str, code: u16, ours: &str) {
        match self.take(code) {
            Some(g) => t.text(name, ours, Some(g.value.as_str())),
            None => {
                let got = self.peek().map(|g| g.code);
                fail(t, name, format!("expected DXF group {code}, found {got:?}"));
            }
        }
    }

    fn finish(&self, t: &mut Tally, subclass_name: &str) {
        if self.pos < self.groups.len() {
            fail(
                t,
                subclass_name,
                format!(
                    "{} trailing DXF group(s) left unread",
                    self.groups.len() - self.pos
                ),
            );
        }
    }
}

fn check_values(ours: &AcadSectionViewStyle, rec: &Record, t: &mut Tally) {
    let mut md = GroupCursor::new(subclass(rec, "AcDbModelDocViewStyle").iter().collect());
    md.int(t, "unknown_head", 70, i64::from(ours.unknown_head));
    md.text(t, "name", 3, &ours.name);
    md.int(t, "model_doc_flag", 290, i64::from(ours.model_doc_flag));
    if md.has_more() {
        md.text(t, "name_alias", 300, &ours.name_alias);
        md.int(t, "r2018_unknown", 90, i64::from(ours.r2018_unknown));
    }
    md.finish(t, "AcDbModelDocViewStyle");

    // Handles (340) live in the handle stream and block markers (71 = 0..=4)
    // are DXF-only section tags.
    let sv_groups: Vec<&Group> = subclass(rec, "AcDbSectionViewStyle")
        .iter()
        .filter(|g| g.code != 340 && g.code != 71)
        .collect();
    let mut sv = GroupCursor::new(sv_groups);
    sv.int(t, "section_version", 70, i64::from(ours.section_version));
    sv.int(t, "flags", 90, i64::from(ours.flags));
    sv.opt_color(t, "identifier_color", &ours.identifier_color);
    sv.real(t, "identifier_height", 40, ours.identifier_height);
    sv.opt_color(t, "arrow_symbol_color", &ours.arrow_symbol_color);
    sv.real(t, "arrow_symbol_size", 40, ours.arrow_symbol_size);
    sv.text(
        t,
        "identifier_exclude_characters",
        300,
        &ours.identifier_exclude_characters,
    );
    sv.real(t, "identifier_offset", 40, ours.identifier_offset);
    sv.int(
        t,
        "identifier_tail_int_a",
        90,
        i64::from(ours.identifier_tail_int_a),
    );
    sv.real(t, "identifier_tail_size", 40, ours.identifier_tail_size);
    sv.int(
        t,
        "identifier_tail_int_b",
        90,
        i64::from(ours.identifier_tail_int_b),
    );
    sv.int(
        t,
        "cutting_plane_line_weight",
        90,
        i64::from(ours.cutting_plane_line_weight),
    );
    sv.opt_color(
        t,
        "cutting_plane_line_color",
        &ours.cutting_plane_line_color,
    );
    sv.int(t, "end_line_weight", 90, i64::from(ours.end_line_weight));
    sv.opt_color(t, "end_line_color", &ours.end_line_color);
    sv.real(t, "end_line_length", 40, ours.end_line_length);
    sv.real(t, "end_line_middle_size", 40, ours.end_line_middle_size);
    sv.real(t, "end_line_overshoot", 40, ours.end_line_overshoot);
    sv.opt_color(t, "view_label_color", &ours.view_label_color);
    sv.real(t, "view_label_text_height", 40, ours.view_label_text_height);
    sv.int(
        t,
        "view_label_position",
        90,
        i64::from(ours.view_label_position),
    );
    sv.real(t, "view_label_offset", 40, ours.view_label_offset);
    sv.int(
        t,
        "view_label_attachment",
        90,
        i64::from(ours.view_label_attachment),
    );
    sv.text(t, "view_label_pattern", 300, &ours.view_label_pattern);
    sv.opt_color(t, "hatch_color", &ours.hatch_color);
    sv.opt_color(t, "hatch_background_color", &ours.hatch_background_color);
    sv.text(t, "hatch_pattern_name", 300, &ours.hatch_pattern_name);
    sv.real(t, "hatch_scale", 40, ours.hatch_scale);
    sv.int(
        t,
        "hatch_transparency",
        90,
        i64::from(ours.hatch_transparency),
    );
    sv.int(t, "hatch_flag_a", 290, i64::from(ours.hatch_flag_a));
    sv.int(t, "hatch_flag_b", 290, i64::from(ours.hatch_flag_b));
    sv.int(
        t,
        "hatch_angle_count",
        90,
        i64::from(ours.hatch_angle_count),
    );
    for (i, &angle) in ours.hatch_angles.iter().enumerate() {
        sv.real(t, &format!("hatch_angles[{i}]"), 40, angle);
    }
    sv.finish(t, "AcDbSectionViewStyle");
}

fn compare(decoded: &DecodedEntity, rec: Option<&Record>, t: &mut Tally) -> bool {
    let DecodedEntity::SectionViewStyle(ours) = decoded else {
        return false;
    };
    if let Some(rec) = rec {
        check_values(ours, rec, t);
    }
    true
}

fn main() -> ExitCode {
    twin::run(
        &Probe {
            tag: "ACDBSECTIONVIEWSTYLE",
            class: Some("ACDBSECTIONVIEWSTYLE"),
            kind: None,
            dxf_kind: "ACDBSECTIONVIEWSTYLE",
            decodes_on: |_| true,
            note: "; omitted values are the R2000 group 62 colours the export drops; unverified \
                   by value: the 32-bit BL form past 255 on group 90 slots (every corpus value \
                   is under 256, where BS and BL are bit-identical), the roles of the zero flags \
                   (model_doc_flag, r2018_unknown, hatch_flag_a, hatch_flag_b), and the handles \
                   in the handle stream (group 340)",
        },
        compare,
    )
}
