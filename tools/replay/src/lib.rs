//! Runs a few scenes and reports a digest of every bit of the result, so that
//! desktop and browser builds can be compared. Run `tools/replay/compare.sh`.

use fs_bodies::{Drag, Force, Medium, NewBody, Solid, Surface, World};
use fs_core::{Random, Spacetime, V3, v3};
use fs_curved::{Hole, Path, bend};
use fs_fields::presets;
use fs_fluids::{Flow, Pump};
use fs_heat::{Cycle, Cylinder, Edge, Engine, Pin, Plate, SOLIDS};
use fs_nuclei::chamber::{Slab, Source};
use fs_nuclei::matter::{AIR, ALUMINIUM};
use fs_nuclei::{Chamber, Reaction, Shower, find, reactor};
use fs_optics::flat::{Filling, Flat, Glow};
use fs_optics::table::{Piece, Shine, Table, What};
use fs_optics::{Bench, Colour, Fans, Film, Filter, GLASSES, Polar, Round, Row, Thing};
use fs_particles::{ARGON, Kind, Setup};
use fs_quantum::{Gaps, Laser, Pairs, Plan, Scale, Shells, Start, Track, Tube, levels, tube::METALS};
use fs_space::{
    Body as Mass, Hold as Held, Joint as Tie, Kind as Sort, NewBody as Placed, World as Everything,
};
use fs_stars::{Galaxy, Star, universe::Universe};
use fs_waves::{Buzzer, Driven, End, Line, Pocket, Room, Shake, Sheet, Speaker, Wall};

const BODIES: u32 = 6;
const FIELDS: u32 = presets::SETTINGS.len() as u32 + 2;
const WAVES: u32 = 3;
/// Gas, liquid and heat.
const MATTER: u32 = 4;
const LIGHT: u32 = 4;
/// In three dimensions.
const SOLID: u32 = 5;
/// Quantum waves, nuclei, strong gravity, stars, galaxies and the shared space.
const MODERN: u32 = 8;
pub const SCENES: u32 = BODIES + FIELDS + WAVES + MATTER + LIGHT + SOLID + MODERN;

#[unsafe(no_mangle)]
pub extern "C" fn scenes() -> u32 {
    SCENES
}

#[unsafe(no_mangle)]
pub extern "C" fn digest(scene: u32) -> u64 {
    let before = BODIES + FIELDS + WAVES + MATTER + LIGHT + SOLID;
    if scene >= before {
        return match scene - before {
            0 => trapped(),
            1 => gaps(),
            2 => nuclei(),
            3 => falling(),
            4 => bench(),
            5 => stars(),
            6 => far_away(),
            _ => shared(),
        };
    }
    let before = before - SOLID;
    if scene >= before {
        return solids(scene - before);
    }
    let before = before - LIGHT;
    if scene >= before {
        return match scene - before {
            0 => rays(),
            1 => slits(),
            2 => films(),
            _ => table(),
        };
    }
    if scene >= BODIES + FIELDS + WAVES {
        return match scene - BODIES - FIELDS - WAVES {
            0 => gas(),
            1 => flow(),
            2 => plate(),
            _ => engine(),
        };
    }
    if scene >= BODIES + FIELDS {
        return waves(scene - BODIES - FIELDS);
    }
    if scene >= BODIES {
        return fields(scene - BODIES);
    }
    let mut w = match scene {
        0 => springs(Spacetime::Galilean),
        1 => orbits(),
        2 => near_earth(),
        3 => heap(),
        4 => stack(),
        _ => slope(),
    };
    w.run(if scene < 3 { 20_000 } else { 3_000 });
    w.digest()
}

fn mix(values: impl IntoIterator<Item = f64>) -> u64 {
    let eat = |d: u64, x: f64| (d ^ x.to_bits()).wrapping_mul(0x0100_0000_01b3).rotate_left(23);
    values.into_iter().fold(0xcbf2_9ce4_8422_2325, eat)
}

/// Two heavy stars that spin, a world that falls in, and balls that bounce.
fn shared() -> u64 {
    let placed = |body, at, velocity, turning| Placed { velocity, turning, ..Placed::new(body, at) };
    let star = Mass::new(Sort::Dead, 2.8e30, 1.2e4);
    let world = Mass::new(Sort::Planet, 6e24, 6.4e6);
    let far = [
        placed(star, v3(-1e8, 0.0, 0.0), v3(0.0, 0.0, 5e5), v3(0.0, 200.0, 50.0)),
        placed(star, v3(1e8, 0.0, 0.0), v3(0.0, 0.0, -5e5), v3(90.0, 200.0, 0.0)),
        placed(world, v3(3e8, 4e7, 0.0), v3(-3e5, 0.0, 4e5), V3::ZERO),
    ];
    let mut a = Everything::new(&far, 5.0, 1e4, 5e3);
    (0..300).for_each(|_| a.step());
    let ball = |charge, x: f64, v: f64| {
        let body = Mass { charge, ..Mass::new(Sort::Ball, 0.1, 0.05) };
        placed(body, v3(x, 0.02 * x, 0.0), v3(v, 0.0, 0.1), V3::ZERO)
    };
    let near = [ball(5e-7, -0.3, 0.2), ball(-5e-7, 0.3, -0.1), ball(0.0, 0.9, -0.7)];
    let mut b = Everything::new(&near, 0.01, 1e-3, 60.0);
    (0..300).for_each(|_| b.step());
    // A box that falls on its corner, a car, and a wheel on a spring.
    let earth = Mass { friction: 0.6, ..Mass::new(Sort::Planet, 5.96e24, 6.36e6) };
    let on = |body, x: f64, high: f64, v: V3| placed(body, v3(x, 6.36e6 + high, 0.0), v, V3::Z);
    let ground = [
        placed(earth, V3::ZERO, V3::ZERO, V3::ZERO),
        on(Mass::new_box(9.6, v3(0.4, 0.3, 0.4)), 0.0, 0.4, v3(1.0, 0.0, 0.2)),
        Placed { turning: V3::ZERO, ..on(Mass::car(900.0, v3(4.4, 1.0, 1.8)), 8.0, 0.82, v3(5.0, 0.0, 0.0)) },
        on(Mass::new(Sort::Wheel, 5.0, 0.25), -2.0, 0.3, v3(-1.0, 0.0, 0.0)),
    ];
    let spring = Tie { a: 3, b: 1, hook: V3::ZERO, hold: Held::Spring { length: 2.0, stiff: 40.0 } };
    let mut c = Everything::held_by(&[spring], &ground, 0.01, 0.02, 20.0);
    (0..200).for_each(|_| c.step());
    let all = |w: &Everything| {
        let places = (0..w.count()).map(|i| w.place(i));
        places.flat_map(|p| [p.at, p.push, p.spin]).flat_map(|v| v.to_array()).collect::<Vec<_>>()
    };
    mix(all(&a).into_iter().chain(all(&b)).chain(all(&c)).chain([a.error(), b.error(), c.error()]))
}

/// Molecules, a piston, a warm wall, and enough of them to use threads.
fn gas() -> u64 {
    let kinds = vec![Kind::new(ARGON, 5000), Kind::new(ARGON / 4.0, 800).pairs()];
    let mut gas = Setup::of([160e-9, 100e-9, 0.0], kinds, 300.0).build();
    gas.warm(0, Some(500.0));
    gas.move_piston(140e-9, 200.0);
    gas.run(300);
    gas.digest()
}

fn flow() -> u64 {
    let mut flow = Flow::new([60, 24], 1e-3, 900.0, 0.02, 1e-3);
    flow.set_pump(Some(Pump { from: 0, to: 8, rise: 4.0 }));
    flow.set_solids(|x, y| u8::from((x - 0.03) * (x - 0.03) + (y - 0.01) * (y - 0.01) < 2e-5) * 2);
    flow.run(3000);
    flow.digest()
}

fn plate() -> u64 {
    let mut p = Plate::new([20, 12], 2e-3, 0.005, SOLIDS[2], 293.0, 0.2);
    (0..12).for_each(|y| p.set_material(9, y, SOLIDS[3]));
    p.set_edge(0, Edge::Held(373.0));
    p.pins_mut().push(Pin { cell: [15, 5], temperature: 273.0 });
    p.run(100);
    mix((0..20).map(|x| p.temperature(x, 4)).chain([p.heat().1]))
}

fn engine() -> u64 {
    let cycle =
        Cycle { engine: Engine::Carnot, hot: 600.0, cold: 300.0, least: 1e-3, ratio: 3.0, period: 5.0 };
    let mut c = Cylinder::new(8.314, 20.0, cycle, 1e-3);
    c.run(20_000);
    mix([c.temperature(), c.work(), c.heat()[0], c.made()])
}

const ELECTRON: f64 = 9.109_383_7e-31;
const JOULES: f64 = 1.602_176_634e-19;

/// A packet that meets a hill between ends that swallow it, levels, and light
/// that frees electrons.
fn trapped() -> u64 {
    let hill = |i: usize| if (200..216).contains(&i) { 1.5 * JOULES } else { 0.0 };
    let energy: Vec<f64> = (0..400).map(hill).collect();
    let found = levels(&energy, 2.5e-11, ELECTRON, 4);
    let mut line = fs_quantum::Line::new(ELECTRON, 2.5e-11, 4e-17, energy).open_ends(60, 0.5 * JOULES);
    line.packet(3e-9, 5e-10, (2.0 * ELECTRON * JOULES).sqrt());
    (0..600).for_each(|_| line.step());
    let mut tube = Tube::new(METALS[0], 4.5e-7, 5);
    (0..2000).for_each(|_| tube.step());
    mix(line.psi().iter().flat_map(|z| [z.re, z.im]).chain(found.iter().map(|l| l.energy)).chain([
        line.gone()[1],
        tube.fastest(),
        tube.current(),
    ]))
}

/// Both gaps, one of them watched.
fn gaps() -> u64 {
    let gaps = Gaps { width: 1.5e-9, apart: 5e-9, open: [true; 2], watched: true };
    let mut sheet = fs_quantum::Sheet::new(ELECTRON, 1e-9, 8.0, Plan::wall(gaps, 1e-9 / 8.0));
    (0..150).for_each(|_| sheet.step());
    mix(sheet.caught().iter().copied().chain((0..2000).map(|i| sheet.density(i * 21))))
}

/// A molecule that shakes, an atom's shells, spins and a laser.
fn bench() -> u64 {
    let scale = Scale { points: 240, side: 5e-12, step: 5e-18, levels: 2 };
    let start = Start { at: 6e-10, wide: 1e-10, energy: 0.0 };
    let atoms = vec![fs_quantum::Thing::atom(4.5e-10), fs_quantum::Thing::atom(7.5e-10)];
    let mut track = Track::new(scale, 0.0, atoms, false, start);
    track.loose = true;
    track.settle(0);
    (0..300).for_each(|_| track.step());
    track.look(5e-11);
    let carbon = Shells::new(6, true);
    let mut row = fs_quantum::Row::new(&[0.0, 1.0, 2.5]);
    let mut pairs = Pairs::new([0.3, 1.4]);
    let mut laser = Laser::new(6.0, 0.8);
    (0..1500).for_each(|_| {
        row.step();
        pairs.step();
        laser.step();
    });
    pairs.many(500);
    mix(track
        .psi()
        .iter()
        .flat_map(|z| [z.re, z.im])
        .chain(track.atoms().flat_map(|a| [a.at, a.speed]))
        .chain([
            carbon.frees(),
            carbon.radius(),
            laser.lifted() as f64,
            laser.counts.copied as f64,
            laser.power,
        ])
        .chain(row.magnets.iter().map(|m| f64::from(m.out[0])))
        .chain(pairs.seen.iter().map(|s| f64::from(s[0]))))
}

fn nuclei() -> u64 {
    let get = |id: &str| find(id).expect("listed");
    let mut wood = Chamber::new([1.0, 1.0], 1e9, 6);
    (0..500).for_each(|i| wood.add_atom(get("carbon-14"), V3::X * (0.001 * f64::from(i))));
    (0..200).for_each(|_| wood.step());
    let mut sky = Shower::new(1e4, 0.99, 1e6, 2e-7, 7);
    (0..1000).for_each(|_| sky.step());
    let mut pile = reactor([12, 8], 0.055, 1e-6, 8);
    (0..4).for_each(|_| pile.shoot(get("neutron"), v3(0.01, 0.0, 0.0), V3::X * 0.1));
    (0..1500).for_each(|_| pile.step());
    // Rays through air, a magnet's field and metal.
    let mut rays = Chamber::new([0.16, 0.1], 2e-11, 10);
    (rays.fill, rays.field) = (&AIR, 0.05);
    for id in ["americium-241", "strontium-90", "barium-137m"] {
        rays.sources.push(Source { what: get(id), r: V3::ZERO, often: 1e9, spread: 3.0 });
    }
    rays.slabs.push(Slab { stuff: &ALUMINIUM, at: V3::X * 0.05, half: [0.002, 0.1], thinner: 4.0 });
    (0..400).for_each(|_| rays.step());
    let mut quarks = Chamber::new([4e-15, 3e-15], 1e-26, 11);
    quarks.add_bag(get("proton"), V3::ZERO);
    (0..300).for_each(|_| quarks.step());
    let decay = Reaction::of(&["neutron"], &["proton", "electron", "antineutrino"]);
    let out = decay.happen(0.0, &mut Random::new(9)).unwrap_or_default();
    let flying = |c: &Chamber| c.flyers().iter().flat_map(|f| f.p.to_array()).collect::<Vec<_>>();
    mix([wood.atoms.len() as f64, sky.ended().1 as f64, pile.happened as f64, rays.heat.get()]
        .into_iter()
        .chain(flying(&pile))
        .chain(flying(&rays))
        .chain(quarks.bags.iter().flat_map(|b| b.quarks.iter().flat_map(|q| q.r.to_array())))
        .chain(out.iter().flat_map(|f| f.p.to_array())))
}

/// A ship and a flash of light close to a black hole.
fn falling() -> u64 {
    let hole = Hole::round(8.5e36);
    let r = V3::X * hole.edge();
    let mut ship = Path::thrown(hole, r * 6.0, V3::Y * 9e7);
    let mut flash = Path::flash(hole, r * -9.0 + V3::Y * 3.0 * hole.edge(), V3::X);
    for _ in 0..300 {
        ship.advance(4.0);
        flash.advance(4.0);
    }
    let end = [ship.own(), bend(hole, 4.0 * hole.edge()).unwrap_or(0.0)];
    mix(ship.r().to_array().into_iter().chain(flash.r().to_array()).chain(end))
}

/// A cloud that falls in, and a dead core that is fed until only neutrons hold
/// it up.
fn stars() -> u64 {
    use fs_core::constants::SUN_MASS;
    let mut cloud = Star::cloud(SUN_MASS, 1e15, 10.0, 0.0, 40);
    for _ in 0..400 {
        cloud.go(3e9, 200);
    }
    let mut core = Star::dead(1e11, 24);
    (core.calm, core.cooling) = (2.0, 2.0);
    core.grow(1.6 * SUN_MASS / core.rest.iter().sum::<f64>());
    core.go(10.0, 20_000);
    assert!(core.rho[0] > 1e17, "it falls in");
    let all: Vec<f64> = [&cloud, &core].into_iter().flat_map(|s| s.r.iter().chain(&s.u).copied()).collect();
    assert!(all.iter().all(|x| x.is_finite()));
    mix(all)
}

/// Stars that go round a galaxy, and space that grows.
fn far_away() -> u64 {
    let (mut galaxy, mut space) = (Galaxy::new(200), Universe::ours());
    for _ in 0..500 {
        galaxy.step(5e13);
        space.step(5e14);
    }
    mix(galaxy.stars.iter().flat_map(|s| s.r.to_array()).chain([space.a]))
}

/// A ball flung at cans, dominoes pulled over, a tumble, a gyroscope and toys.
fn solids(scene: u32) -> u64 {
    use fs_solids::{Change, World, presets};
    let mut w = match scene {
        0 => presets::cans(),
        1 => presets::dominoes(),
        2 => presets::phones(),
        3 => presets::wheel(),
        _ => presets::toys(),
    }
    .world;
    if scene == 0 {
        let ball = w.find("Ball").unwrap();
        w.change(ball, Change::Velocity { velocity: v3(5.0, 1.2, 0.1), by: World::START });
    }
    if scene == 1 {
        let first = w.find("Domino 1").unwrap();
        for _ in 0..250 {
            w.pull(first, v3(0.0, 0.04, 0.0), V3::X * 0.12, 0.02);
            w.step();
        }
    }
    w.run(1000);
    w.digest()
}

/// White light through a prism, a lens and a mirror.
fn rays() -> u64 {
    let lamp = |colour, fan| fs_optics::Kind::Lamp { colour, polar: Polar::Mixed, fan };
    let bench = Bench::new(
        1.0,
        vec![
            Thing::new(lamp(Colour::White, Fans::One), -0.6, -0.2).turned(0.4),
            Thing::new(lamp(Colour::One(532e-9), Fans::Spread { half: 0.2, count: 9 }), -0.6, 0.1),
            Thing::new(fs_optics::Kind::Prism { side: 0.3, glass: GLASSES[2] }, -0.1, 0.0),
            Thing::new(fs_optics::Kind::Lens { bends: [4.0, 2.0], high: 0.12, glass: GLASSES[0] }, 0.2, 0.05),
            Thing::new(fs_optics::Kind::Mirror { bend: 2.0, high: 0.2 }, 0.6, 0.0),
        ],
    );
    let trace = bench.trace();
    let focus = bench.focuses(&trace).into_iter().map(|f| f.thin());
    mix(trace.rays.iter().flat_map(|r| [r.to.x, r.to.y, r.total()]).chain(focus))
}

fn slits() -> u64 {
    let mut flat = Flat::new([120, 80], 5e-8, 20, Glow { at: 1.3e-6, wave: 6e-7, peak: 1.0 });
    flat.fill(|r| {
        let solid = (r.x - 2e-6).abs() < 1e-7 && ((r.y - 2e-6).abs() - 5e-7).abs() > 2e-7;
        if solid { Filling::Metal } else { Filling::Clear(1.0) }
    });
    flat.watch(2.3e-6);
    flat.run(400);
    flat.digest()
}

/// Light of two gases on the optical table, through half a mirror and bits of glass.
fn table() -> u64 {
    let lamp = |gas, y| Piece::new(What::Beam { shine: Shine::Gas(gas), wide: 0.0, half: 1.5e-6 }, 2.0, y);
    let dust = What::Dust { half: [1e-6, 1e-6], count: 12, radius: 6e-8, seed: 5 };
    let mut table = Table::new(
        [160, 160],
        vec![
            lamp(0, 3.0),
            lamp(4, 5.0),
            Piece::new(What::Coat { half: 1.5e-6 }, 3.5, 3.5).turned(0.7),
            Piece::new(dust, 5.0, 5.0),
        ],
    );
    table.run(400);
    mix(table.strands().iter().map(|s| s.flat.digest() as f64).chain(table.brightness()))
}

/// Round openings, films and filters.
fn films() -> u64 {
    let round = Round { diameter: 0.1 };
    let film = Film { above: 1.0, film: 1.34, below: 1.52 };
    let filters = vec![Filter { at: 0.0, angle: 0.3 }, Filter { at: 1e-6, angle: 1.1 }];
    let mut row = Row::new(5e-7, None, filters, 40);
    (0..300).for_each(|_| row.step());
    let e = row.field(1.3e-6).to_array();
    mix((0..50)
        .map(|i| round.far(f64::from(i) * 3e-7, 55e-8))
        .chain((0..50).map(|i| film.reflected(f64::from(i) * 2e-8, 55e-8, 0.8)))
        .chain(row.means().iter().map(|m| m.total()))
        .chain(e))
}

/// The field scenes of the app, then its two boxes of light.
fn fields(scene: u32) -> u64 {
    let boxes = FIELDS - 2;
    if scene >= boxes {
        let mut grid = if scene == boxes { presets::antenna() } else { presets::light_pushes() }.grid;
        grid.run(100);
        return grid.digest();
    }
    let s = (presets::SETTINGS[scene as usize].1)();
    let mut lab = s.lab;
    lab.run(300);
    // What is worked out for the eye too, such as field lines.
    let eye = lab.eye(fs_fields::Lab::START);
    let lines = [fs_fields::Line::Electric, fs_fields::Line::Magnetic]
        .into_iter()
        .flat_map(|l| eye.lines(l, 6, s.centre, 2.0 * s.reach));
    lines
        .flatten()
        .flat_map(|r| r.to_array())
        .fold(lab.digest(), |h, x| (h ^ x.to_bits()).wrapping_mul(0x0100_0000_01b3))
}

fn springs(spacetime: Spacetime) -> World {
    let mut r = Random::new(1);
    let mut w = World::new(spacetime, 1e-3);
    let mut last = World::START;
    for i in 0..8 {
        let next = w.add(NewBody::point(&format!("p{i}"), r.range(0.5, 2.0)), last, r.flat(2.0), r.flat(1.0));
        w.add_force(Force::Spring { a: next, b: last, k: r.range(5.0, 50.0), rest: 0.7 });
        last = next;
    }
    w.settle();
    w
}

fn orbits() -> World {
    let mut r = Random::new(2);
    let mut w = World::new(Spacetime::Galilean, 1.0);
    let sun = w.add(NewBody::point("sun", 1e20), World::START, V3::ZERO, V3::ZERO);
    for i in 0..5 {
        w.add(NewBody::point(&format!("p{i}"), 1e16), sun, r.flat(1e7) + V3::X * 2e7, V3::Y * 15.0);
    }
    w.add_force(Force::Gravity);
    w.settle();
    w
}

/// Real gravity, drag, and a chain of rods.
fn near_earth() -> World {
    let mut r = Random::new(3);
    let mut w = World::new(Spacetime::Galilean, 1e-3);
    let (_, ground) = w.add_earth();
    let hook = w.add_free("hook", ground, V3::Y * 20.0, V3::ZERO);
    let mut last = hook;
    for i in 0..4 {
        let next = w.add(NewBody::point(&format!("p{i}"), r.range(0.5, 2.0)), last, V3::X, V3::ZERO);
        w.add_force(Force::Rod { a: next, b: last, length: 1.0 });
        last = next;
    }
    w.add_force(Force::Gravity);
    let law = Drag::Linear { b: 0.05 };
    w.add_force(Force::Drag { on: last, medium: Medium { anchor: ground }, law });
    w
}

/// Every kind of touch: corners, faces and round things that hit, slide and rest.
fn heap() -> World {
    let mut r = Random::new(4);
    let mut w = World::new(Spacetime::Galilean, 1e-3);
    let (_, ground) = w.add_earth();
    for i in 0..8 {
        let solid = match i % 3 {
            0 => Solid::Disk { radius: r.range(0.2, 0.4) },
            1 => Solid::rectangle(r.range(0.4, 0.9), r.range(0.3, 0.6)),
            _ => Solid::regular(3 + i % 4, r.range(0.3, 0.45)),
        };
        let body = NewBody::new(&format!("b{i}"), r.range(0.5, 3.0), solid).angle(r.range(0.0, 6.0));
        w.add(body, ground, v3(r.range(-0.5, 0.5), 1.0 + 1.2 * i as f64, 0.0), V3::ZERO);
    }
    w.add_force(Force::Gravity);
    w.add_force(Force::Contact { between: None, surface: Surface { bounce: 0.3, stick: 0.6, slide: 0.4 } });
    w.settle();
    w
}

fn stack() -> World {
    let mut w = World::new(Spacetime::Galilean, 1e-3);
    let (_, ground) = w.add_earth();
    for i in 0..6 {
        let block = NewBody::new(&format!("b{i}"), 1.0 + f64::from(i), Solid::rectangle(1.0, 0.5));
        w.add(block, ground, v3(0.05 * f64::from(i), 0.25 + 0.5 * f64::from(i), 0.0), V3::ZERO);
    }
    w.add_force(Force::Gravity);
    w.add_force(Force::Contact { between: None, surface: Surface::rough(0.2, 0.5) });
    w.settle();
    w
}

/// A wheel that rolls and a hoop that slips, on the same slope.
fn slope() -> World {
    let mut w = World::new(Spacetime::Galilean, 1e-3);
    let foot = w.add_free("foot", World::START, V3::ZERO, V3::X);
    let normal = v3(0.6, 0.8, 0.0);
    for (name, solid, along) in
        [("wheel", Solid::Sphere { radius: 0.3 }, 0.0), ("hoop", Solid::Hoop { radius: 0.5 }, 3.0)]
    {
        let at = normal * solid.round().unwrap() + v3(-0.8, 0.6, 0.0) * along;
        w.add(NewBody::new(name, 2.0, solid), foot, at, V3::ZERO);
    }
    w.add_force(Force::UniformGravity { source: foot, g: v3(0.0, -9.8, 0.0) });
    w.add_force(Force::Floor { anchor: foot, normal, surface: Surface::rough(0.0, 0.3) });
    w.settle();
    w
}

fn waves(scene: u32) -> u64 {
    match scene {
        0 => oscillator(),
        1 => string(),
        _ => room(),
    }
}

fn oscillator() -> u64 {
    let mut d = Driven::new(1.3, 40.0, 0.7, 2.0, 0.9, 1e-3).from(0.1, -0.2);
    (0..20_000).for_each(|_| d.step());
    d.x().to_bits() ^ d.velocity().to_bits().rotate_left(17) ^ d.tally.heat.get().to_bits().rotate_left(34)
}

/// Every part of a string: a hand, a joint, an open end, drag and a buzzer.
fn string() -> u64 {
    let mut l = Line::new(4.0, 300, 0.5, |x| if x < 2.0 { 0.1 } else { 0.3 }, |_| 1.6)
        .ends(End::Moved(Shake { amplitude: 0.05, frequency: 1.7, begin: 0.0 }), End::Open)
        .drag(0.02)
        .stiffness(9.0);
    l.buzzer = Some(Buzzer { start: 1.0, velocity: 0.3, force: 0.1, frequency: 3.0, reach: 0.1 });
    l.listen(3.0, -0.1);
    (0..10_000).for_each(|_| l.step());
    l.digest() ^ l.ears[0].frequency().map_or(0, f64::to_bits)
}

fn room() -> u64 {
    let mut room = Room::empty([6.0, 4.0]);
    room.speakers.push(Speaker {
        start: v3(-1.5, 0.2, 0.0),
        velocity: v3(40.0, 10.0, 0.0),
        frequency: 500.0,
        begin: 0.0,
        flow: 1e-3,
        radius: 0.2,
    });
    room.walls.push(Wall { a: v3(0.5, -1.6, 0.0), b: v3(0.8, -0.2, 0.0), thick: 0.15 });
    room.pockets.push(Pocket { at: v3(0.6, 0.9, 0.0), radius: 0.5, warmth: 0.6 });
    let mut s = Sheet::new(room, 90);
    s.listen(v3(1.5, 0.0, 0.0), V3::ZERO);
    (0..1_000).for_each(|_| s.step());
    s.digest() ^ s.ears[0].frequency().map_or(0, f64::to_bits)
}
