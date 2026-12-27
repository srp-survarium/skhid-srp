//! One small picture for each seat, so that the author sees what he names: the map round it from above and aside, the
//! seat's top and the man's boots and facing marked.

#![forbid(unsafe_code)]

use std::fmt::Write;

use mapdata::Vec3;

use super::find::Found;

const TILE: f32 = 240.0;
const COLUMNS: usize = 6;
/// What is drawn round a seat, metres.
const ROUND_M: f32 = 1.6;
const PIXELS_PER_M: f32 = 70.0;
/// From how far above the picture is taken: the sine and cosine of 35 degrees.
const DOWN: (f32, f32) = (0.574, 0.819);

/// The pictures as one SVG file.
pub fn sheet(triangles: &[[Vec3; 3]], seats: &[(String, Found)]) -> String {
    let rows = seats.len().div_ceil(COLUMNS).max(1);
    let (width, height) = (TILE * COLUMNS as f32, TILE * rows as f32);
    let mut svg = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" font-family=\"sans-serif\">\n");
    for (number, (name, seat)) in seats.iter().enumerate() {
        let (x, y) = ((number % COLUMNS) as f32 * TILE, (number / COLUMNS) as f32 * TILE);
        let _ = writeln!(svg, "<svg x=\"{x}\" y=\"{y}\" width=\"{TILE}\" height=\"{TILE}\"><rect width=\"100%\" height=\"100%\" fill=\"#20242a\"/>");
        picture(&mut svg, triangles, seat);
        let _ = writeln!(svg, "<text x=\"6\" y=\"16\" fill=\"#fff\" font-size=\"13\">{name}  {:.2} m</text></svg>", seat.height);
    }
    svg.push_str("</svg>\n");
    svg
}

fn picture(svg: &mut String, triangles: &[[Vec3; 3]], seat: &Found) {
    let facing = seat.facing.to_radians();
    let ahead = Vec3::new(facing.sin(), 0.0, facing.cos());
    let side = Vec3::new(ahead.z, 0.0, -ahead.x);
    // Seen from before him and to his left.
    let turned = 0.6_f32;
    let right = side * turned.cos() + ahead * turned.sin();
    let toward = ahead * turned.cos() - side * turned.sin();
    let middle = seat.boots - ahead * 0.35;
    let place = |point: Vec3| {
        let from = point - middle;
        let (across, near) = (from.dot(right), from.dot(toward));
        let up = from.y * DOWN.1 - near * DOWN.0;
        (TILE / 2.0 - across * PIXELS_PER_M, TILE * 0.62 - up * PIXELS_PER_M, near * DOWN.1 + from.y * DOWN.0)
    };
    let is_near = |corner: &Vec3| (*corner - middle).length() <= ROUND_M && corner.y <= seat.boots.y + 1.8;
    type SheetFace = (f32, [(f32, f32, f32); 3], u8);
    let mut faces: Vec<SheetFace> = triangles
        .iter()
        .filter(|corners| corners.iter().any(is_near))
        .map(|corners| {
            let drawn = corners.map(place);
            let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
            let level = if normal.length() > 0.0 { (normal.y / normal.length()).abs() } else { 0.0 };
            let depth = drawn.iter().map(|corner| corner.2).sum::<f32>() / 3.0;
            (depth, drawn, 70 + (level * 110.0) as u8)
        })
        .collect();
    faces.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, [a, b, c], grey) in faces {
        let _ = writeln!(
            svg,
            "<polygon points=\"{:.1},{:.1} {:.1},{:.1} {:.1},{:.1}\" fill=\"rgb({grey},{grey},{grey})\" stroke=\"#111\" stroke-width=\"0.3\"/>",
            a.0, a.1, b.0, b.1, c.0, c.1
        );
    }
    // His seat, then a line from between his boots the way he looks.
    let hips = seat.boots - ahead * 0.5 + Vec3::new(0.0, seat.height, 0.0);
    let corners = [(-0.2, -0.15), (0.2, -0.15), (0.2, 0.15), (-0.2, 0.15)].map(|(across, along)| place(hips + side * across + ahead * along));
    let points: Vec<String> = corners.iter().map(|(x, y, _)| format!("{x:.1},{y:.1}")).collect();
    let _ = writeln!(svg, "<polygon points=\"{}\" fill=\"#e33\" fill-opacity=\"0.6\"/>", points.join(" "));
    let (from, to) = (place(seat.boots + Vec3::new(0.0, 0.02, 0.0)), place(seat.boots + ahead * 0.4 + Vec3::new(0.0, 0.02, 0.0)));
    let _ = writeln!(svg, "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"#fd0\" stroke-width=\"3\"/>", from.0, from.1, to.0, to.1);
    let _ = writeln!(svg, "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"5\" fill=\"#fd0\"/>", from.0, from.1);
}
