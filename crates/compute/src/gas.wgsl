// A planar gas of like molecules, by the recipe of `crates/sims/particles`:
// U = ε(1 − r²/d²)³ between two, and ε(1 − x/w)³ at a wall. Positions and
// momenta are whole numbers, so the order in which neighbours are met does not
// matter, momentum is conserved exactly, and time can be turned round.

struct Settings {
    size: vec2i,
    cells: vec2u,
    count: u32,
    // Momentum units in the momentum that crosses one unit of position a step.
    finer: f32,
    // Units in a diameter, and in the skin of a wall.
    reach: f32,
    skin: f32,
    // Half a step's push, per unit of distance and at a wall.
    pair: f32,
    wall: f32,
    // Width of a cell in units.
    width: vec2f,
}

const NOBODY = 0xffffffffu;

@group(0) @binding(0) var<uniform> s: Settings;
@group(0) @binding(1) var<storage, read_write> r: array<vec2i>;
@group(0) @binding(2) var<storage, read_write> p: array<vec2i>;
@group(0) @binding(3) var<storage, read_write> push: array<vec2i>;
// The molecule last put in each cell, and for each molecule the one before it.
@group(0) @binding(4) var<storage, read_write> first: array<atomic<u32>>;
@group(0) @binding(5) var<storage, read_write> next: array<u32>;

// Rounds both directions alike, so that whole(-x) == -whole(x).
fn whole(x: vec2f) -> vec2i {
    return vec2i(x + 0.5 * sign(x));
}

fn cell_of(at: vec2i) -> vec2u {
    let c = vec2i(floor(vec2f(at) / s.width));
    return vec2u(clamp(c, vec2i(0), vec2i(s.cells) - 1));
}

@compute @workgroup_size(64)
fn clear(@builtin(global_invocation_id) id: vec3u) {
    if id.x < s.cells.x * s.cells.y {
        atomicStore(&first[id.x], NOBODY);
    }
}

@compute @workgroup_size(64)
fn drift(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i >= s.count {
        return;
    }
    p[i] += push[i];
    r[i] += whole(vec2f(p[i]) / s.finer);
    enter(i);
}

@compute @workgroup_size(64)
fn sort(@builtin(global_invocation_id) id: vec3u) {
    if id.x < s.count {
        enter(id.x);
    }
}

fn enter(i: u32) {
    let c = cell_of(r[i]);
    next[i] = atomicExchange(&first[c.y * s.cells.x + c.x], i);
}

fn feel(i: u32) -> vec2i {
    let at = r[i];
    let c = vec2i(cell_of(at));
    let reach = i32(s.reach);
    var f = vec2i(0);
    for (var y = max(c.y - 1, 0); y <= min(c.y + 1, i32(s.cells.y) - 1); y++) {
        for (var x = max(c.x - 1, 0); x <= min(c.x + 1, i32(s.cells.x) - 1); x++) {
            var j = atomicLoad(&first[u32(y) * s.cells.x + u32(x)]);
            // A list is never longer than the number of molecules.
            for (var guard = 0u; j != NOBODY && guard < s.count; guard++) {
                let apart = at - r[j];
                if j != i && all(abs(apart) < vec2i(reach)) {
                    let d = vec2f(apart);
                    let left = 1.0 - dot(d, d) / (s.reach * s.reach);
                    if left > 0.0 {
                        f += whole(s.pair * left * left * d);
                    }
                }
                j = next[j];
            }
        }
    }
    let low = max(1.0 - vec2f(at) / s.skin, vec2f(0.0));
    let high = max(1.0 - vec2f(s.size - at) / s.skin, vec2f(0.0));
    return f + whole(s.wall * low * low) - whole(s.wall * high * high);
}

@compute @workgroup_size(64)
fn kick(@builtin(global_invocation_id) id: vec3u) {
    if id.x < s.count {
        push[id.x] = feel(id.x);
        p[id.x] += push[id.x];
    }
}

// The first push, which has not yet moved anything.
@compute @workgroup_size(64)
fn start(@builtin(global_invocation_id) id: vec3u) {
    if id.x < s.count {
        push[id.x] = feel(id.x);
    }
}
