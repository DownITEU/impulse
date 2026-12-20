use model::Point;

/// The smallest box holding `points`: its top left and bottom right.
pub fn extent(points: impl IntoIterator<Item = Point>) -> Option<(Point, Point)> {
    let mut points = points.into_iter();
    let first = points.next()?;
    Some(points.fold((first, first), |(low, high), at| {
        (Point { x: low.x.min(at.x), y: low.y.min(at.y) }, Point { x: high.x.max(at.x), y: high.y.max(at.y) })
    }))
}

/// Even-odd ray casting, after rejecting points outside the ring's extent.
pub fn inside(at: Point, outline: &[Point], bounds: Option<(Point, Point)>) -> bool {
    let Some((low, high)) = bounds else { return false };
    if at.x < low.x || at.x > high.x || at.y < low.y || at.y > high.y {
        return false;
    }
    edges(outline).fold(false, |inside, (a, b)| inside ^ crosses(at, a, b))
}

fn edges(outline: &[Point]) -> impl Iterator<Item = (Point, Point)> {
    outline.iter().copied().zip(outline.iter().copied().cycle().skip(1))
}

fn crosses(at: Point, a: Point, b: Point) -> bool {
    (a.y > at.y) != (b.y > at.y) && at.x < a.x + (at.y - a.y) * (b.x - a.x) / (b.y - a.y)
}

/// For a batch sorted by y, an edge can only cross rays between its two endpoints.
pub(crate) fn crossings(outline: &[Point], rows: &[(usize, Point)], mut hit: impl FnMut(usize)) {
    for (a, b) in edges(outline) {
        let start = rows.partition_point(|(_, p)| p.y < a.y.min(b.y));
        let end = rows.partition_point(|(_, p)| p.y < a.y.max(b.y));
        for &(index, at) in &rows[start..end] {
            if crosses(at, a, b) {
                hit(index);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batched_rays_agree_with_hit_testing_at_vertices_and_between_edges() {
        let ring = [Point { x: 0., y: 0. }, Point { x: 4., y: 2. }, Point { x: 0., y: 4. }, Point { x: 1., y: 2. }];
        let rows: Vec<_> =
            (0..=8).flat_map(|y| (0..=8).map(move |x| Point { x: f64::from(x) / 2., y: f64::from(y) / 2. })).enumerate().collect();
        let mut covered = vec![false; rows.len()];
        crossings(&ring, &rows, |i| covered[i] ^= true);
        for (i, at) in rows {
            assert_eq!(covered[i], inside(at, &ring, extent(ring)), "{at:?}");
        }
    }

    #[test]
    fn only_points_in_the_ring_are_inside_its_region() {
        let triangle = [Point { x: 0., y: 0. }, Point { x: 1., y: 0. }, Point { x: 0., y: 1. }];
        let bounds = extent(triangle);
        assert_eq!(bounds, Some((Point { x: 0., y: 0. }, Point { x: 1., y: 1. })));
        assert!(inside(Point { x: 0.2, y: 0.2 }, &triangle, bounds));
        assert!(!inside(Point { x: 0.8, y: 0.8 }, &triangle, bounds));
        assert!(!inside(Point { x: 1.5, y: 0.5 }, &triangle, bounds));
        assert!(!inside(Point { x: 0.5, y: 0.5 }, &[], extent([])));
    }
}
