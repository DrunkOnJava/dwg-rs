//! Does the MESH (subdivision mesh) field list close on every release,
//! and do its values equal AutoCAD's DXF export, all the way to the
//! last field?
//!
//! # What this proves
//!
//! For every MESH record (the `MESH` custom class) of every drawing under the
//! corpus directory this reports whether the crate's decoder closed exactly on
//! the record's data-stream boundary (ARCHITECTURE.md §7i). Where the corpus
//! holds AutoCAD's DXF export of the drawing, it walks the `AcDbSubDMesh`
//! group of the DXF entity whose handle (group 5) matches and compares, in
//! order, each group's code and value:
//!
//! ```text
//! 71 version  72 blend crease  91 subdivision level
//! 92 vertex count, then 10/20/30 per vertex
//! 93 face-list size, then 90 per entry (a vertex count, then its indices)
//! 94 edge count, then 90 per endpoint
//! 95 crease count, then 140 per crease
//! 90 the trailing count after the creases
//! ```
//!
//! Every value is compared, so a record that agrees has been read in
//! full: 926 values for a 62-vertex mesh.
//!
//! ```sh
//! python3 -I tools/corpus/fetch.py --dest ../dwg-corpus
//! cargo run --release --example probe_mesh -- ../dwg-corpus
//! ```

#[path = "support/twin.rs"]
mod twin;

use dwg::entities::DecodedEntity;
use dwg::entities::mesh::Mesh;
use std::process::ExitCode;
use twin::{Probe, Record, Tally};

/// The record's values as `(group code, value)` pairs, in the order the
/// DXF writes the `AcDbSubDMesh` group.
fn sequence(m: &Mesh) -> Vec<(u16, f64)> {
    let mut out = vec![
        (71, f64::from(m.version)),
        (72, f64::from(u8::from(m.blend_crease))),
        (91, f64::from(m.subdivision_level)),
        (92, m.vertices.len() as f64),
    ];
    for v in &m.vertices {
        out.extend([(10, v.x), (20, v.y), (30, v.z)]);
    }
    let face_list: usize = m.faces.iter().map(|f| 1 + f.len()).sum();
    out.push((93, face_list as f64));
    for f in &m.faces {
        out.push((90, f.len() as f64));
        out.extend(f.iter().map(|&i| (90, f64::from(i))));
    }
    out.push((94, m.edges.len() as f64));
    for &(a, b) in &m.edges {
        out.extend([(90, f64::from(a)), (90, f64::from(b))]);
    }
    out.push((95, m.creases.len() as f64));
    out.extend(m.creases.iter().map(|&c| (140, c)));
    // The decoder accepts only a trailing count of 0 (anything else is
    // an error), so a decoded record's count is 0.
    out.push((90, 0.0));
    out
}

fn compare(decoded: &DecodedEntity, rec: Option<&Record>, t: &mut Tally) -> bool {
    let DecodedEntity::Mesh(m) = decoded else {
        return false;
    };
    let Some(rec) = rec else {
        return true;
    };
    // The groups after the `AcDbSubDMesh` subclass marker, up to the next marker.
    let theirs: Vec<&twin::Group> = rec
        .groups
        .iter()
        .skip_while(|g| !(g.code == 100 && g.value == "AcDbSubDMesh"))
        .skip(1)
        .take_while(|g| g.code != 100)
        .collect();
    let ours = sequence(m);
    t.int(
        "number of AcDbSubDMesh groups",
        ours.len() as i64,
        Some(theirs.len() as i64),
    );
    for (k, (code, value)) in ours.iter().enumerate() {
        match theirs.get(k) {
            Some(g) if g.code == *code => t.real(&format!("group {code} #{k}"), *value, g.real()),
            Some(g) => t.int(
                &format!("group code #{k}"),
                i64::from(*code),
                Some(i64::from(g.code)),
            ),
            None => t.real(&format!("group {code} #{k}"), *value, None),
        }
    }
    true
}

fn main() -> ExitCode {
    twin::run(
        &Probe {
            tag: "MESH",
            class: Some("MESH"),
            kind: None,
            dxf_kind: "MESH",
            decodes_on: |_| true,
            note: "; the trailing count after the creases is read only where it is 0 (any \
                   other value is refused), and R14 records, which have no DXF twin in the \
                   corpus, are held to their data-stream boundary alone",
        },
        compare,
    )
}
