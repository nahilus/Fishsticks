// One step of sound in a flat room: the same equation and the same order as
// `Sheet` in crates/sims/waves, in 32-bit. See sound.rs.

struct Settings {
    cells: vec2u,
    speakers: u32,
    unused: u32,
}

struct Speaker {
    at: vec2f,       // in cells
    narrow: f32,     // 1 / radius², in cells
    push: f32,       // added to `rate` in the middle, for half a step
}

@group(0) @binding(0) var<uniform> settings: Settings;
@group(0) @binding(1) var<uniform> number: vec4u;           // of this step in the batch
@group(0) @binding(2) var<storage, read> speakers: array<Speaker>;
// Two numbers in each: the square of the part of a cell that a wave crosses in
// a step, which is 0 in a wall, and what damping leaves of `rate` in a step.
@group(0) @binding(3) var<storage, read> medium: array<u32>;
@group(0) @binding(4) var<storage, read> psi: array<f32>;
@group(0) @binding(5) var<storage, read_write> rate: array<f32>;   // h ∂ψ/∂t, half a step later
@group(0) @binding(6) var<storage, read_write> next: array<f32>;

// Between two cells the resistances of the two halves add.
fn link(a: f32, b: f32) -> f32 {
    return select(0.0, 2.0 * a * b / (a + b), a * b > 0.0);
}

@compute @workgroup_size(8, 8)
fn step(@builtin(global_invocation_id) id: vec3u) {
    let n = settings.cells;
    if id.x >= n.x || id.y >= n.y {
        return;
    }
    let c = id.y * n.x + id.x;
    let here = psi[c];
    let own = unpack2x16unorm(medium[c]);
    if own.x == 0.0 {
        rate[c] = 0.0;
        next[c] = 0.0;
        return;
    }
    var pull = 0.0;
    if id.x > 0u {
        pull += link(own.x, unpack2x16unorm(medium[c - 1u]).x) * (psi[c - 1u] - here);
    }
    if id.x + 1u < n.x {
        pull += link(own.x, unpack2x16unorm(medium[c + 1u]).x) * (psi[c + 1u] - here);
    }
    if id.y > 0u {
        pull += link(own.x, unpack2x16unorm(medium[c - n.x]).x) * (psi[c - n.x] - here);
    }
    if id.y + 1u < n.y {
        pull += link(own.x, unpack2x16unorm(medium[c + n.x]).x) * (psi[c + n.x] - here);
    }
    pull *= 0.5;
    let first = number.x * settings.speakers;
    for (var i = first; i < first + settings.speakers; i++) {
        let s = speakers[i];
        let away = vec2f(id.xy) - s.at;
        let q = max(1.0 - dot(away, away) * s.narrow, 0.0);
        pull -= s.push * q * q;
    }
    // The end of the last step, the damping of both, and the start of this one.
    let now = (rate[c] + pull) * own.y + pull;
    rate[c] = now;
    next[c] = here + now;
}
