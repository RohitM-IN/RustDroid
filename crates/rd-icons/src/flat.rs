//! Curves made into straight pieces, and only as many points as the shape needs.

pub type Point = (f32, f32);

/// How many pieces a curve is cut into before those that add nothing are dropped.
const PIECES: u16 = 24;

/// The points of a quadratic curve after `from`.
pub fn quadratic(from: Point, control: Point, to: Point, out: &mut Vec<Point>) {
    for step in 1..=PIECES {
        let t = f32::from(step) / f32::from(PIECES);
        let mix =
            |a: f32, b: f32, c: f32| (1.0 - t).powi(2) * a + 2.0 * (1.0 - t) * t * b + t * t * c;
        out.push((mix(from.0, control.0, to.0), mix(from.1, control.1, to.1)));
    }
}

/// The points of a cubic curve after `from`.
pub fn cubic(from: Point, first: Point, second: Point, to: Point, out: &mut Vec<Point>) {
    for step in 1..=PIECES {
        let t = f32::from(step) / f32::from(PIECES);
        let u = 1.0 - t;
        let mix = |a: f32, b: f32, c: f32, d: f32| {
            u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d
        };
        out.push((
            mix(from.0, first.0, second.0, to.0),
            mix(from.1, first.1, second.1, to.1),
        ));
    }
}

/// How far `point` is from the piece between `a` and `b`.
fn away(point: Point, a: Point, b: Point) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let long = dx * dx + dy * dy;
    let along = if long > 0.0 {
        (((point.0 - a.0) * dx + (point.1 - a.1) * dy) / long).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (point.0 - a.0 - along * dx).hypot(point.1 - a.1 - along * dy)
}

/// The fewest of `points` that stay within `slack` of the line through them all.
pub fn thinned(points: &[Point], slack: f32) -> Vec<Point> {
    let [first, .., last] = points else {
        return points.to_vec();
    };
    let inner = &points[1..points.len() - 1];
    let farthest = inner
        .iter()
        .enumerate()
        .map(|(at, &p)| (at + 1, away(p, *first, *last)))
        .max_by(|a, b| a.1.total_cmp(&b.1));
    match farthest {
        Some((at, distance)) if distance > slack => {
            let mut left = thinned(&points[..=at], slack);
            left.pop();
            left.extend(thinned(&points[at..], slack));
            left
        }
        _ => vec![*first, *last],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn straight_runs_lose_their_middle_and_curves_keep_their_shape() {
        let straight: Vec<Point> = (0..10).map(|x| (x as f32, 0.0)).collect();
        assert_eq!(thinned(&straight, 0.1), [(0.0, 0.0), (9.0, 0.0)]);
        let mut curve = vec![(0.0, 0.0)];
        quadratic((0.0, 0.0), (50.0, 100.0), (100.0, 0.0), &mut curve);
        let kept = thinned(&curve, 1.0);
        assert!(kept.len() > 4 && kept.len() < curve.len());
        assert!(kept.iter().any(|p| p.1 > 45.0));
    }
}
