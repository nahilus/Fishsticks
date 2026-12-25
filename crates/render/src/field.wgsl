// A grid of numbers in a buffer, drawn as colours. See field.rs.

struct Look {
    corner: vec2f,     // the grid's lower left corner, in points from the top left
    cell: f32,         // width of a cell in points
    full: f32,         // the number that has nearly its full colour
    size: vec2f,       // of the view, in points
    cells: vec2u,
    low: vec4f,
    zero: vec4f,
    high: vec4f,
}

@group(0) @binding(0) var<uniform> look: Look;
@group(0) @binding(1) var<storage, read> values: array<f32>;

struct Point {
    @builtin(position) clip: vec4f,
    @location(0) at: vec2f,
}

@vertex
fn vertex(@builtin(vertex_index) i: u32) -> Point {
    let corner = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return Point(vec4f(corner * 2.0 - 1.0, 0.0, 1.0), vec2f(corner.x, 1.0 - corner.y) * look.size);
}

fn value(p: vec2i) -> f32 {
    let q = vec2u(clamp(p, vec2i(0), vec2i(look.cells) - 1));
    return values[q.y * look.cells.x + q.x];
}

@fragment
fn pixel(p: Point) -> @location(0) vec4f {
    let q = vec2f(p.at.x - look.corner.x, look.corner.y - p.at.y) / look.cell;
    if any(q < vec2f(0.0)) || any(q > vec2f(look.cells)) {
        discard;
    }
    let s = q - 0.5;
    let i = vec2i(floor(s));
    let f = fract(s);
    let below = mix(value(i), value(i + vec2i(1, 0)), f.x);
    let above = mix(value(i + vec2i(0, 1)), value(i + vec2i(1, 1)), f.x);
    let x = mix(below, above, f.y) / look.full;
    let strength = x / sqrt(1.0 + x * x);
    return vec4f(mix(look.zero, select(look.low, look.high, x > 0.0), abs(strength)).rgb, 1.0);
}
