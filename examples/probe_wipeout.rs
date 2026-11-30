//! Does the WIPEOUT field list, the raster-image record that
//! `src/entities/wipeout.rs` reads with IMAGE's decoder, close on every
//! corpus record, and do its values equal AutoCAD's DXF export? (#478)
//!
//! For every WIPEOUT record of every drawing under the corpus directory this
//! reports whether the decoder closed exactly on the record's data-stream
//! boundary, and, where the corpus holds AutoCAD's DXF export of the drawing,
//! compares what it read with the entity of the same handle (group 5): the
//! insertion point (10, 20, 30), the U and V vectors (11 to 32), the image size
//! (13, 23), the display flags (70), clipping (280), brightness (281), contrast
//! (282), fade (283), the clip mode (290, which the DXF writes from R2010), the
//! clip boundary type (71), its vertex count (91) and each vertex (14, 24).
//!
//! ```sh
//! python3 -I tools/corpus/fetch.py --dest ../dwg-corpus
//! cargo run --release --example probe_wipeout -- ../dwg-corpus
//! ```

#[path = "support/twin.rs"]
mod twin;

use dwg::entities::DecodedEntity;
use dwg::entities::image::ClipBoundary;
use std::process::ExitCode;
use twin::{Group, Probe, Record, Tally};

fn compare(decoded: &DecodedEntity, rec: Option<&Record>, t: &mut Tally) -> bool {
    let DecodedEntity::Wipeout(ours) = decoded else {
        return false;
    };
    let Some(rec) = rec else {
        return true;
    };
    let int = |code: u16| rec.first(code).and_then(Group::int);
    let real = |code: u16| rec.first(code).and_then(Group::real);
    t.real("insertion x (10)", ours.insertion_point.x, real(10));
    t.real("insertion y (20)", ours.insertion_point.y, real(20));
    t.real("insertion z (30)", ours.insertion_point.z, real(30));
    t.real("u x (11)", ours.u_vector.x, real(11));
    t.real("u y (21)", ours.u_vector.y, real(21));
    t.real("u z (31)", ours.u_vector.z, real(31));
    t.real("v x (12)", ours.v_vector.x, real(12));
    t.real("v y (22)", ours.v_vector.y, real(22));
    t.real("v z (32)", ours.v_vector.z, real(32));
    t.real("image width (13)", ours.image_size.x, real(13));
    t.real("image height (23)", ours.image_size.y, real(23));
    t.int("display flags (70)", i64::from(ours.display_flags), int(70));
    t.int("clipping (280)", i64::from(ours.clipping), int(280));
    t.int("brightness (281)", i64::from(ours.brightness), int(281));
    t.int("contrast (282)", i64::from(ours.contrast), int(282));
    t.int("fade (283)", i64::from(ours.fade), int(283));
    t.int("clip mode (290)", i64::from(ours.clip_mode), int(290));
    let (kind, points) = match &ours.clip_boundary {
        ClipBoundary::Rectangle {
            lower_left,
            upper_right,
        } => (1, vec![*lower_left, *upper_right]),
        ClipBoundary::Polygon(points) => (2, points.clone()),
    };
    t.int("clip boundary type (71)", kind, int(71));
    let xs: Vec<Option<f64>> = rec
        .groups
        .iter()
        .filter(|g| g.code == 14)
        .map(Group::real)
        .collect();
    let ys: Vec<Option<f64>> = rec
        .groups
        .iter()
        .filter(|g| g.code == 24)
        .map(Group::real)
        .collect();
    // A polygon the DXF closes by writing its first vertex again after the
    // last: its count is one more than the record's, and that last vertex is
    // compared with the record's first.
    let closed_in_dxf = kind == 2
        && !points.is_empty()
        && xs.len() == points.len() + 1
        && ys.len() == points.len() + 1;
    if closed_in_dxf {
        t.int(
            "clip vertex count (91), with the DXF's closing vertex",
            points.len() as i64 + 1,
            int(91),
        );
        t.real(
            "closing vertex x (14), the first again",
            points[0].x,
            xs[points.len()],
        );
        t.real(
            "closing vertex y (24), the first again",
            points[0].y,
            ys[points.len()],
        );
    } else {
        t.int("clip vertex count (91)", points.len() as i64, int(91));
    }
    for (k, point) in points.iter().enumerate() {
        t.real(
            &format!("clip vertex {k} x (14)"),
            point.x,
            xs.get(k).copied().flatten(),
        );
        t.real(
            &format!("clip vertex {k} y (24)"),
            point.y,
            ys.get(k).copied().flatten(),
        );
    }
    true
}

fn main() -> ExitCode {
    twin::run(
        &Probe {
            tag: "WIPEOUT",
            class: Some("WIPEOUT"),
            kind: None,
            dxf_kind: "WIPEOUT",
            decodes_on: |_| true,
            note: "; unverified by value: the graphics-preview block before the fields, and \
                   anything the DXF does not write",
        },
        compare,
    )
}
