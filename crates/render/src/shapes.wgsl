// Everything the app draws under its panels. Positions are pixels, y down.

struct View {
    size: vec2f,
    origin: vec2f,
    axis: vec2f,
    major: f32,
    minor_per_major: f32,
    paper: vec4f,
    line: vec4f,
}

@group(0) @binding(0) var<uniform> view: View;

fn to_clip(p: vec2f) -> vec4f {
    return vec4f(p.x / view.size.x * 2.0 - 1.0, 1.0 - p.y / view.size.y * 2.0, 0.0, 1.0);
}

fn premultiply(c: vec4f, cover: f32) -> vec4f {
    let a = c.a * cover;
    return vec4f(c.rgb * a, a);
}

// ---- grid ---------------------------------------------------------------

struct GridPoint {
    @builtin(position) clip: vec4f,
    @location(0) at: vec2f,
}

@vertex
fn grid_vertex(@builtin(vertex_index) i: u32) -> GridPoint {
    let corner = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return GridPoint(vec4f(corner * 2.0 - 1.0, 0.0, 1.0), vec2f(corner.x, 1.0 - corner.y) * view.size);
}

// How much of this pixel is covered by lines `spacing` apart.
fn lines(p: vec2f, spacing: f32, width: f32) -> f32 {
    let q = p / spacing;
    let away = abs(q - round(q)) * spacing;
    let nearest = min(away.x, away.y);
    return clamp(width * 0.5 + 0.5 - nearest, 0.0, 1.0);
}

@fragment
fn grid_pixel(in: GridPoint) -> @location(0) vec4f {
    let d = in.at - view.origin;
    let p = vec2f(dot(d, view.axis), dot(d, vec2f(-view.axis.y, view.axis.x)));
    let minor = view.major / view.minor_per_major;
    // Minor lines fade in as they spread out, so zooming has no jumps.
    let fade = smoothstep(9.0, 26.0, minor);
    let cover = max(lines(p, view.major, 1.3) * 0.85, lines(p, minor, 1.0) * 0.42 * fade);
    let ink = view.line.a * cover;
    return vec4f(mix(view.paper.rgb, view.line.rgb, ink), 1.0);
}

// ---- filled shapes --------------------------------------------------------

struct SolidPoint {
    @builtin(position) clip: vec4f,
    @location(0) colour: vec4f,
}

@vertex
fn solid_vertex(@location(0) at: vec2f, @location(1) colour: vec4f) -> SolidPoint {
    return SolidPoint(to_clip(at), colour);
}

@fragment
fn solid_pixel(in: SolidPoint) -> @location(0) vec4f {
    return premultiply(in.colour, 1.0);
}

// ---- bars, discs and arrowheads ---------------------------------------------

struct MarkPoint {
    @builtin(position) clip: vec4f,
    @location(0) at: vec2f,
    @location(1) @interpolate(flat, either) ends: vec4f,
    @location(2) @interpolate(flat, either) shape: vec4f,
    @location(3) @interpolate(flat, either) fill: vec4f,
    @location(4) @interpolate(flat, either) edge: vec4f,
}

@vertex
fn mark_vertex(
    @builtin(vertex_index) i: u32,
    @location(0) ends: vec4f,
    @location(1) shape: vec4f,
    @location(2) fill: vec4f,
    @location(3) edge: vec4f,
) -> MarkPoint {
    let a = ends.xy;
    let b = ends.zw;
    let span = b - a;
    let long = length(span);
    let along = select(vec2f(1.0, 0.0), span / max(long, 1e-6), long > 1e-6);
    let across = vec2f(-along.y, along.x);
    let reach = max(shape.x, shape.y) + 1.5;
    let right = i == 1u || i == 2u || i == 4u;
    let top = i == 2u || i == 4u || i == 5u;
    let base = select(a - along * reach, b + along * reach, right);
    let at = base + across * select(-reach, reach, top);
    return MarkPoint(to_clip(at), at, ends, shape, fill, edge);
}

@fragment
fn mark_pixel(in: MarkPoint) -> @location(0) vec4f {
    let a = in.ends.xy;
    let span = in.ends.zw - a;
    let square = dot(span, span);
    let t = select(0.0, clamp(dot(in.at - a, span) / max(square, 1e-12), 0.0, 1.0), square > 1e-12);
    var distance = length(in.at - a - span * t) - mix(in.shape.x, in.shape.y, t);
    if in.shape.y < 0.0 {
        // An arrowhead: flat at a, a point at b.
        let long = sqrt(square);
        let along = dot(in.at - a, span) / long;
        let across = abs(dot(in.at - a, vec2f(-span.y, span.x)) / long);
        let slant = (across * long + along * in.shape.x - in.shape.x * long) / length(vec2f(long, in.shape.x));
        distance = max(-along, slant);
    }
    var cover = clamp(0.5 - distance, 0.0, 1.0);
    if in.shape.w > 0.0 {
        let phase = fract(t * sqrt(square) / (2.0 * in.shape.w));
        cover *= select(0.0, 1.0, phase < 0.5);
    }
    let inside = clamp(0.5 - (distance + in.shape.z), 0.0, 1.0);
    let colour = mix(in.edge, in.fill, select(1.0, inside, in.shape.z > 0.0));
    return premultiply(colour, cover);
}
