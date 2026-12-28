pub type Point = [f32; 2];

pub fn segment_squared(p: Point, a: Point, b: Point) -> f32 {
    let dot = |u: Point, v: Point| u[0] * v[0] + u[1] * v[1];
    let v = [b[0] - a[0], b[1] - a[1]];
    let delta = [p[0] - a[0], p[1] - a[1]];
    let t = (dot(delta, v) / dot(v, v).max(0.000001)).clamp(0., 1.);
    let d = [delta[0] - v[0] * t, delta[1] - v[1] * t];
    dot(d, d)
}

/// Contour fermé rempli si le rayon est nul, polyligne ouverte sinon.
pub fn distance(points: &[Point], radius: f32, p: Point) -> f32 {
    if points.is_empty() {
        return f32::INFINITY;
    }
    let mut d = f32::INFINITY;
    let mut inside = false;
    let mut a = points[points.len() - 1];
    for (index, &b) in points.iter().enumerate() {
        if radius == 0. || index != 0 {
            d = d.min(segment_squared(p, a, b));
            if (a[1] > p[1]) != (b[1] > p[1])
                && p[0] < a[0] + (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1])
            {
                inside = !inside;
            }
        }
        a = b;
    }
    if radius > 0. {
        d.sqrt() - radius
    } else if inside {
        -d.sqrt()
    } else {
        d.sqrt()
    }
}

#[test]
fn signed_distance_and_open_strokes() {
    let corners = [[0., 0.], [8., 0.], [8., 8.], [0., 8.]];
    assert_eq!(distance(&corners, 0., [4., 4.]), -4.);
    assert_eq!(distance(&corners, 0., [-1., 4.]), 1.);
    assert_eq!(distance(&corners, 1., [0., 4.]), 3.);
    assert_eq!(segment_squared([3., 4.], [0., 0.], [0., 0.]), 25.);
}
