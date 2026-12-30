//! Where the pointer is among a screen's nodes.
use super::*;
use crate::ui::PointerPixel;

/// A point of the window, or of one node's space.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Point {
    pub x: f64,
    pub y: f64,
}

impl From<Point> for (f64, f64) {
    fn from(at: Point) -> Self {
        (at.x, at.y)
    }
}

impl Scene<'_> {
    /// The frontmost of these nodes with anything drawn under a point of
    /// the window, as the meaning the screen gives it. A node hidden, or
    /// inside a hidden one, is not there. What is not listed lets the
    /// pointer through, so a list says all that can be hit.
    pub fn pick<T: Copy>(&self, at: Point, among: &[(Item, T)]) -> Option<T> {
        let nodes: Vec<_> = among.iter().map(|&(node, _)| node.0).collect();
        let hit = self.0.pick((at.x, at.y), &nodes)?;
        among
            .iter()
            .find(|(node, _)| node.0 == hit)
            .map(|&(_, meaning)| meaning)
    }

    /// A point of the window in a node's own space, from the whole pixel
    /// the cursor is drawn at.
    pub fn within(&self, node: impl Into<Item>, at: Point) -> Point {
        let (x, y) = PointerPixel::at(at.x, at.y).local(self.0.world(node.into().0));
        Point { x, y }
    }

    /// Where a test or a probe can point at a control. `None` while it is
    /// hidden, faded out or outside the window.
    pub(in crate::ui) fn control_point(
        &self,
        control: crate::Control,
        node: Item,
    ) -> Option<crate::ControlPoint> {
        let view = self.0;
        let shown = std::iter::once(node.0)
            .chain(view.ancestors(node.0))
            .take_while(|&id| id != view.stage)
            .all(|id| {
                view.visual(id, |d| d.visible && d.color.a_multiply.to_f64() > 0.) == Some(true)
            });
        if !shown || !view.attached(node.0) {
            return None;
        }
        let r = view.control_bounds(node.0, Some(view.stage));
        // A half pixel up, as the converted movies' points.
        let (x, y) = (
            (r.x + r.width / 2. + 0.5).floor(),
            (r.y + r.height / 2. + 0.5).floor(),
        );
        let (width, height) = self.window_size();
        if r.width <= 0. || r.height <= 0. || x < 0. || y < 0. {
            return None;
        }
        let centre = (x as u32, y as u32);
        let (px, py) = view.pointer();
        (centre.0 < width && centre.1 < height).then_some(crate::ControlPoint {
            control,
            centre,
            contains_pointer: r.contains(px, py),
        })
    }
}
