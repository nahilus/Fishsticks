//! CON-1 to CON-6 and ENE-5.

use fs_bodies::{Books, Force, Friction, Impact, NewBody, Sabotage, Solid, Surface, World};
use fs_core::math::{atan, cos, sin, tan, turn};
use fs_core::{Anchor, Id, Observer, Random, Spacetime, System, V3, v3};
use fs_laws::harness::{broken, close, converges, fails_as_predicted, holds, keep_books};
use fs_laws::{State, Verdict, check_contact};

const G: f64 = 9.8;

fn space(h: f64) -> World {
    World::new(Spacetime::Galilean, h)
}

fn disk(name: &str, mass: f64, radius: f64) -> NewBody {
    NewBody::new(name, mass, Solid::Disk { radius })
}

fn block(name: &str, mass: f64, width: f64, height: f64) -> NewBody {
    NewBody::new(name, mass, Solid::rectangle(width, height))
}

fn everywhere(surface: Surface) -> Force {
    Force::Contact { between: None, surface }
}

/// A real Earth with a flat enough ground, and gravity.
fn on_earth(h: f64) -> (World, Id, Id) {
    let mut w = space(h);
    let (earth, ground) = w.add_earth();
    w.add_force(Force::Gravity);
    (w, earth, ground)
}

/// The same, and whether any contact lasted longer than an impact.
fn run_crash(w: &mut World, steps: u64, books: &mut [&mut Books]) -> (Vec<Impact>, bool) {
    let (mut all, mut lasted) = (vec![], false);
    for _ in 0..steps {
        all.extend(run_checked(w, 1, books));
        lasted |= w.contacts().iter().any(|c| c.press > 1e-9);
    }
    (all, lasted)
}

/// Run and collect every impact, checking the contact laws at each step.
fn run_checked(w: &mut World, steps: u64, books: &mut [&mut Books]) -> Vec<Impact> {
    let mut all = vec![];
    for _ in 0..steps {
        w.run_with(1, books);
        for v in check_contact(w) {
            assert_ne!(v.state(), State::Broken, "step {}: {v:?}", w.step_number());
        }
        assert!(w.contact_solved(), "not solved at step {}", w.step_number());
        all.extend_from_slice(w.impacts());
    }
    all
}

fn verdicts(w: &World, id: &str) -> Vec<Verdict> {
    check_contact(w).into_iter().filter(|v| v.law.id == id).collect()
}

/// Whether a law breaks at some moment.
fn breaks(w: &mut World, steps: u64, id: &str) -> bool {
    (0..steps).any(|_| {
        w.step();
        verdicts(w, id).iter().any(|v| v.state() == State::Broken)
    })
}

// ---- impact -------------------------------------------------------------

/// Two random shapes thrown at each other in empty space.
fn crash(seed: u64, surface: Surface) -> (World, Id, Id) {
    let mut r = Random::new(seed);
    let mut w = space(2e-3);
    let mut shape = |name: &str| {
        let size = r.range(0.2, 1.0);
        let solid = match r.bits() % 4 {
            0 => Solid::Disk { radius: size },
            1 => Solid::rectangle(size, r.range(0.2, 1.0)),
            2 => Solid::regular(3 + r.bits() as usize % 5, size),
            _ => Solid::Sphere { radius: size },
        };
        let (angle, omega) = (r.range(0.0, 6.0), r.range(-3.0, 3.0));
        (NewBody::new(name, r.range(0.3, 5.0), solid).angle(angle).omega(omega), r.flat(0.2))
    };
    let ((a, _), (b, aim)) = (shape("a"), shape("b"));
    let a = w.add(a, World::START, V3::ZERO, v3(1.0, 0.5, 0.0));
    let from = turn(V3::X, r.range(0.0, 6.0));
    let b = w.add(b, a, from * 3.0 + aim, -from * r.range(2.0, 20.0));
    w.set_parent(b, World::START);
    w.add_force(everywhere(surface));
    w.settle();
    (w, a, b)
}

#[test]
fn con_1_and_2_hold_for_random_impacts_and_every_observer_agrees() {
    let (mut hits, mut pressed) = (0, 0);
    for seed in 0..200 {
        let bounce = Random::new(seed).range(0.0, 1.0);
        let (mut w, a, b) = crash(seed, Surface::smooth(bounce));
        let mover = w.add_free("mover", a, V3::ZERO, v3(-40.0, 25.0, 0.0));
        let views = [
            (w.everything(), Observer::at(World::START)),
            (w.everything(), Observer::at(mover)),
            (w.everything(), Observer::at(b)),
            (System::new([a]), Observer::at(mover)),
        ];
        let mut books: Vec<Books> =
            views.iter().map(|(s, o)| Books::open(&w, s.clone(), o.clone())).collect();
        let mut refs: Vec<&mut Books> = books.iter_mut().collect();
        let (impacts, lasted) = run_crash(&mut w, 1000, &mut refs);
        hits += impacts.len();
        // Turning shapes can press on each other for a while. That is followed
        // in steps, so its energy is only as good as the step.
        let accuracy = if lasted { 2e-2 } else { 1e-10 };
        for b in &books {
            for id in ["MOM-1", "ROT-1", "ENE-1"] {
                holds(b, id, if id == "ENE-1" { accuracy } else { 1e-10 });
            }
        }
        for b in &books[..2] {
            holds(b, "MOM-2", 0.0);
            holds(b, "ROT-2", 0.0);
            holds(b, "ENE-2", accuracy);
        }
        pressed += u32::from(lasted);
        // Heat is what the impacts say, and is the same for everyone.
        let heat: f64 = impacts.iter().map(|i| i.heat).sum();
        assert!((books[0].heat() - heat).abs() <= 1e-12 * heat);
        assert_eq!(books[0].heat(), books[1].heat());
        if heat > 1e-6 && !lasted {
            fails_as_predicted(&books[0], "ENE-3", 1e-10);
            fails_as_predicted(&books[1], "ENE-3", 1e-10);
        }
    }
    assert!(hits > 150 && pressed < 40, "{hits} impacts, {pressed} that lasted");
}

#[test]
fn turning_shapes_that_press_on_each_other_keep_energy_as_the_step_shrinks() {
    for seed in [20, 49, 61, 121, 122, 133] {
        let bounce = Random::new(seed).range(0.0, 1.0);
        converges(2, 1e-3, 400, |steps| {
            let (mut w, ..) = crash(seed, Surface::smooth(bounce));
            w.set_step_size(1.0 / steps as f64);
            let mut books = Books::open(&w, w.everything(), World::START);
            let (_, lasted) = run_crash(&mut w, steps, &mut [&mut books]);
            assert!(lasted);
            holds(&books, "ROT-2", 0.0);
            books.energy_error() / books.energy_scale
        });
    }
}

#[test]
fn con_2_is_the_books_formula_for_a_central_impact() {
    let (ma, mb, va, vb, e) = (2.0, 3.0, 4.0, -1.0, 0.6);
    let mut w = space(0.01);
    let a = w.add(disk("a", ma, 0.1), World::START, V3::ZERO, v3(va, 0.0, 0.0));
    let b = w.add(disk("b", mb, 0.2), World::START, v3(1.0, 0.0, 0.0), v3(vb, 0.0, 0.0));
    w.add_force(everywhere(Surface::rough(e, 0.4)));
    let start = w.add_free("road", World::START, V3::ZERO, V3::ZERO);
    let views = [(w.everything(), start.into())];
    let books = keep_books(&mut w, 50, &views);
    let mu = ma * mb / (ma + mb);
    close(books[0].heat(), 0.5 * mu * (1.0 - e * e) * (va - vb) * (va - vb), 1e-13);
    // Eq. 9.21 and 9.22, for any bounciness.
    let centre = (ma * va + mb * vb) / (ma + mb);
    close(w.velocity(a).by(start).value.x, centre - mb / (ma + mb) * e * (va - vb), 1e-13);
    close(w.velocity(b).by(start).value.x, centre + ma / (ma + mb) * e * (va - vb), 1e-13);
}

#[test]
fn con_3_elastic_impacts_keep_kinetic_energy_and_others_do_not() {
    for seed in 0..60 {
        for bounce in [1.0, 0.5] {
            let (mut w, a, _) = crash(seed, Surface::smooth(bounce));
            let mover = w.add_free("mover", a, V3::ZERO, v3(7.0, 90.0, 0.0));
            let views = [(w.everything(), World::START.into()), (w.everything(), mover.into())];
            let mut books: Vec<Books> = views
                .iter()
                .map(|(s, o): &(System, Observer)| Books::open(&w, s.clone(), o.clone()))
                .collect();
            let mut refs: Vec<&mut Books> = books.iter_mut().collect();
            let (_, lasted) = run_crash(&mut w, 1000, &mut refs);
            for b in books.iter().filter(|_| !lasted) {
                if bounce == 1.0 {
                    holds(b, "ENE-3", 1e-12);
                } else if b.heat() > 1e-6 {
                    fails_as_predicted(b, "ENE-3", 1e-11);
                }
            }
        }
    }
}

#[test]
fn friction_in_an_impact_heats_and_never_makes_energy() {
    let mut rubbed = 0;
    for seed in 0..200 {
        let mut r = Random::new(seed + 500);
        let (mut w, ..) = crash(seed, Surface::rough(r.range(0.0, 1.0), r.range(0.1, 1.5)));
        let mut books = Books::open(&w, w.everything(), World::START);
        let (impacts, lasted) = run_crash(&mut w, 1000, &mut [&mut books]);
        for i in impacts {
            assert!(i.heat + i.friction_heat >= -1e-12, "{i:?}");
            rubbed += u32::from(i.rub != 0.0);
        }
        for id in ["MOM-2", "ROT-2"] {
            holds(&books, id, 0.0);
        }
        holds(&books, "ENE-2", if lasted { 2e-2 } else { 1e-10 });
    }
    assert!(rubbed > 100);
}

#[test]
fn impact_laws_catch_deliberate_bugs() {
    let one = |bug, id: &str| {
        let (mut w, ..) = crash(4, Surface::smooth(0.8));
        w.sabotage = Some(bug);
        breaks(&mut w, 1000, id)
    };
    assert!(one(Sabotage::WrongBounce, "CON-1"));
    assert!(one(Sabotage::WrongBounce, "CON-2"));
    for (bug, id) in
        [(Sabotage::OneSided, "MOM-2"), (Sabotage::SplitPoint, "ROT-2"), (Sabotage::LostHeat, "ENE-2")]
    {
        let (mut w, ..) = crash(4, Surface::smooth(0.5));
        w.sabotage = Some(bug);
        let views = [(w.everything(), World::START.into())];
        broken(&keep_books(&mut w, 1000, &views)[0], id, 1e-10);
    }
    // An elastic bounce that comes back too slowly loses kinetic energy.
    let (mut w, ..) = crash(4, Surface::smooth(1.0));
    w.sabotage = Some(Sabotage::WrongBounce);
    assert!(breaks(&mut w, 1000, "CON-3"));
}

// ---- traps ----------------------------------------------------------------

#[test]
fn a_bouncing_ball_settles_and_its_energy_balances() {
    let error = |steps: u64| {
        let (mut w, earth, ground) = on_earth(3.0 / steps as f64);
        let ball = w.add(disk("ball", 0.5, 0.1), ground, v3(0.0, 1.1, 0.0), V3::ZERO);
        w.add_force(everywhere(Surface::smooth(0.7)));
        w.settle();
        let mover = w.add_free("mover", ground, V3::ZERO, v3(30.0, 5.0, 0.0));
        let views = [(w.everything(), Observer::at(ground)), (w.everything(), Observer::at(mover))];
        let mut books: Vec<Books> =
            views.iter().map(|(s, o)| Books::open(&w, s.clone(), o.clone())).collect();
        let mut refs: Vec<&mut Books> = books.iter_mut().collect();
        let impacts = run_checked(&mut w, steps, &mut refs);
        assert!(impacts.len() > 8, "{}", impacts.len());
        // All of it became heat: mg × 1 m.
        for b in &books {
            holds(b, "MOM-2", 0.0);
            holds(b, "ENE-2", 1e-3);
            holds(b, "ROT-2", 0.0);
        }
        let g = 6.6743e-11 * w.mass(earth) / (6.371e6 * 6.371e6);
        close(books[0].heat(), 0.5 * g, 1e-3);
        assert!(w.velocity(ball).by(ground).value.length() < 1e-9);
        assert!((w.position(ball).by(ground).value.y - 0.1).abs() < 1e-9);
        // Settled after 2v/g × (1 + e)/(1 − e) / 2 + the first fall.
        books[0].energy_error() / books[0].energy_scale
    };
    assert!(error(3000).abs() < 1e-5);
    assert!(error(12000).abs() < 1e-6);
}

#[test]
fn bounce_heights_fall_as_e_squared() {
    let mut w = space(1e-3);
    let table = w.add_free("table", World::START, V3::ZERO, V3::ZERO);
    let ball = w.add(disk("ball", 0.5, 0.1), table, v3(0.0, 1.1, 0.0), V3::ZERO);
    w.add_force(Force::UniformGravity { source: table, g: v3(0.0, -G, 0.0) });
    w.add_force(Force::Floor { anchor: table, normal: V3::Y, surface: Surface::smooth(0.8) });
    let impacts = run_checked(&mut w, 1800, &mut []);
    let speed = (2.0 * G).sqrt();
    let mut now = speed;
    for i in &impacts[..3] {
        // Exact, because each step is divided at the impact.
        close(i.approach, now, 1e-10);
        now *= 0.8;
    }
    assert!(w.position(ball).by(table).value.y > 0.1);
}

#[test]
fn a_fast_ball_does_not_pass_a_thin_wall() {
    let mut w = space(0.1);
    let wall = w.add(block("wall", 1e3, 1e-3, 2.0), World::START, V3::ZERO, V3::ZERO);
    let ball = w.add(disk("ball", 1e-3, 1e-3), wall, v3(-50.0, 0.1, 0.0), v3(3e4, 0.0, 0.0));
    w.add_force(everywhere(Surface::smooth(0.5)));
    w.settle();
    w.run(1);
    let (r, u) = w.relative(ball, wall);
    assert!(r.x < 0.0 && u.x < 0.0, "{r} {u}");
}

#[test]
fn newtons_cradle_is_worked_out_one_impact_at_a_time() {
    let mut w = space(1e-3);
    let mut ids = vec![];
    for i in 0..5 {
        let x = 0.2 * f64::from(i) + if i == 0 { -0.3 } else { 0.0 };
        let u = if i == 0 { v3(2.0, 0.0, 0.0) } else { V3::ZERO };
        ids.push(w.add(disk(&format!("b{i}"), 1.0, 0.1), World::START, v3(x, 0.0, 0.0), u));
    }
    let lab = w.add_free("lab", World::START, V3::ZERO, V3::ZERO);
    w.add_force(everywhere(Surface::smooth(1.0)));
    w.settle();
    let impacts = run_checked(&mut w, 400, &mut []);
    assert_eq!(impacts.len(), 4);
    for (i, &id) in ids.iter().enumerate() {
        let u = w.velocity(id).by(lab).value.x;
        assert!((u - if i == 4 { 2.0 } else { 0.0 }).abs() < 1e-12, "{i} {u}");
    }
}

// ---- friction -------------------------------------------------------------

/// A block on a plank held at an angle. Positions are from the plank's face.
struct Slope {
    w: World,
    block: Id,
    foot: Id,
    /// Down the slope.
    down: V3,
}

fn slope(h: f64, angle: f64, surface: Surface, speed: f64, drift: V3) -> Slope {
    let mut w = space(h);
    let foot = w.add_free("foot", World::START, V3::ZERO, drift);
    let normal = turn(V3::Y, angle);
    let down = v3(-normal.y, normal.x, 0.0);
    let start = normal * 0.25;
    let body = block("block", 2.0, 1.0, 0.5).angle(angle);
    let block = w.add(body, foot, start, down * speed);
    w.add_force(Force::UniformGravity { source: foot, g: v3(0.0, -G, 0.0) });
    w.add_force(Force::Floor { anchor: foot, normal, surface });
    Slope { w, block, foot, down }
}

#[test]
fn con_4_a_block_slips_exactly_when_the_slope_is_steeper_than_its_friction() {
    let mu = 0.5;
    let limit = atan(mu);
    let surface = Surface { bounce: 0.0, stick: mu, slide: 0.3 };
    for drift in [V3::ZERO, v3(12.0, -7.0, 0.0)] {
        for (angle, slips) in [(0.1, false), (limit - 1e-6, false), (limit + 1e-6, true), (0.7, true)] {
            let mut s = slope(1e-3, angle, surface, 0.0, drift);
            run_checked(&mut s.w, 1000, &mut []);
            let r = s.w.relative(s.block, s.foot).0;
            let moved = r.dot(s.down);
            let a = G * (sin(angle) - 0.3 * cos(angle));
            if slips {
                close(moved, 0.5 * a, 1e-5);
            } else {
                assert!(moved.abs() < 1e-9, "{angle} crept {moved:e}");
                assert!(s.w.contacts().iter().all(|c| c.friction == Friction::Holds));
            }
        }
    }
    assert!(tan(limit) > 0.499);
}

#[test]
fn con_4_catches_friction_without_a_limit() {
    let surface = Surface { bounce: 0.0, stick: 0.5, slide: 0.3 };
    let mut s = slope(1e-3, 0.7, surface, 0.0, V3::ZERO);
    s.w.sabotage = Some(Sabotage::Glue);
    assert!(breaks(&mut s.w, 10, "CON-4"));
    // Too weak a grip lets go of a block that should stay.
    let mut s = slope(1e-3, 0.4, surface, 0.0, V3::ZERO);
    s.w.sabotage = Some(Sabotage::WeakGrip);
    s.w.run(100);
    assert!(s.w.relative(s.block, s.foot).0.dot(s.down) > 1e-3);
}

#[test]
fn ene_5_heat_is_friction_times_slip() {
    // A block slides along a heavy board that is free to be dragged along.
    let (m, big, mu, u0) = (2.0, 5.0, 0.4, 3.0);
    let run = |steps: u64, stick: f64| {
        let mut w = space(1.0 / steps as f64);
        let (earth, ground) = w.add_earth();
        let board = w.add(block("board", big, 20.0, 0.2), ground, v3(0.0, 0.1, 0.0), V3::ZERO);
        let top = w.add_marker("top", board, v3(0.0, 0.1, 0.0));
        let box_ = w.add(block("box", m, 0.4, 0.4), top, v3(-5.0, 0.2, 0.0), v3(u0, 0.0, 0.0));
        w.add_force(Force::UniformGravity { source: ground, g: v3(0.0, -G, 0.0) });
        w.add_force(Force::Contact {
            between: Some((board, box_)),
            surface: Surface { bounce: 0.0, stick, slide: mu },
        });
        w.add_force(Force::Contact { between: Some((board, earth)), surface: Surface::smooth(0.0) });
        w.settle();
        let mover = w.add_free("mover", ground, V3::ZERO, v3(-15.0, 3.0, 0.0));
        let start = w.relative(box_, board).0;
        let views = [
            (System::new([board, box_]), Observer::at(ground)),
            (System::new([board, box_]), Observer::at(mover)),
            (System::new([box_]), Observer::at(ground)),
            (w.everything(), Observer::at(board)),
        ];
        let mut books: Vec<Books> =
            views.iter().map(|(s, o)| Books::open(&w, s.clone(), o.clone())).collect();
        let mut refs: Vec<&mut Books> = books.iter_mut().collect();
        run_checked(&mut w, steps, &mut refs);
        let slid = (w.relative(box_, board).0 - start).x;
        for b in &books {
            holds(b, "ENE-1", 1e-3);
            holds(b, "MOM-1", 1e-9);
        }
        fails_as_predicted(&books[0], "ENE-3", 1e-3);
        // Slip lasts until the two move as one: d = u²/2a with a = μg(1 + m/M).
        let a = mu * G * (1.0 + m / big);
        let stop = u0 * u0 / (2.0 * a);
        close(slid, stop, 2e-3);
        let rubbed = |b: &Books| b.causes[1].heat.get();
        close(rubbed(&books[0]), mu * m * G * slid, 2e-3);
        close(rubbed(&books[1]), rubbed(&books[0]), 1e-12);
        // Half stays with the block.
        close(w.internal_energy(box_), rubbed(&books[0]) / 2.0, 1e-6);
        // Then it sticks, and makes no more.
        let heat = books[0].heat();
        let more = keep_books(&mut w, 200, &[(System::new([board, box_]), ground.into())]);
        assert!(more[0].heat().abs() < 1e-12 * heat);
        books[0].energy_error() / books[0].energy_scale
    };
    assert!(run(1000, 0.6).abs() < 1e-5);
    assert!(run(4000, 0.4).abs() < 1e-6);
}

#[test]
fn ene_5_catches_lost_heat() {
    let mut w = space(1e-3);
    let board = w.add(block("board", 5.0, 20.0, 0.2), World::START, V3::ZERO, V3::ZERO);
    let box_ = w.add(block("box", 2.0, 0.4, 0.4), board, v3(-5.0, 0.3, 0.0), v3(3.0, 0.0, 0.0));
    let pull = Force::Spring { a: board, b: box_, k: 0.0, rest: 0.0 };
    w.add_force(pull);
    w.add_force(Force::UniformGravity { source: board, g: v3(0.0, -G, 0.0) });
    w.add_force(everywhere(Surface::rough(0.0, 0.4)));
    w.sabotage = Some(Sabotage::LostHeat);
    let views = [(w.everything(), World::START.into())];
    broken(&keep_books(&mut w, 300, &views)[0], "ENE-2", 1e-3);
}

#[test]
fn a_belt_does_work_on_what_it_carries() {
    let (mu, speed) = (0.3, 2.0);
    let mut w = space(1e-3);
    let hall = w.add_free("hall", World::START, V3::ZERO, V3::ZERO);
    let belt = w.add_free("belt", hall, V3::ZERO, v3(speed, 0.0, 0.0));
    let bag = w.add(block("bag", 4.0, 0.6, 0.4), hall, v3(0.0, 0.2, 0.0), V3::ZERO);
    w.add_force(Force::UniformGravity { source: hall, g: v3(0.0, -G, 0.0) });
    w.add_force(Force::Floor { anchor: belt, normal: V3::Y, surface: Surface::rough(0.0, mu) });
    let one = System::new([bag]);
    let books = keep_books(&mut w, 1500, &[(one.clone(), hall.into()), (one, belt.into())]);
    let kinetic = 0.5 * 4.0 * speed * speed;
    // In the hall friction speeds the bag up; on the belt it slows it down.
    close(books[0].work(), kinetic, 1e-3);
    close(books[1].work(), -kinetic, 1e-3);
    for b in &books {
        holds(b, "ENE-1", 1e-3);
        close(b.heat(), kinetic / 2.0, 1e-3);
    }
    assert!((w.velocity(bag).by(hall).value.x - speed).abs() < 1e-12);
}

#[test]
fn sliding_converges() {
    // Down a real hill of radius 40 m: the normal force changes on the way.
    let error = |steps: u64| {
        let mut w = space(2.0 / steps as f64);
        let hill = w.add(
            NewBody::new("hill", 1e9, Solid::Sphere { radius: 40.0 }),
            World::START,
            V3::ZERO,
            V3::ZERO,
        );
        let puck = w.add(NewBody::point("puck", 1.0), hill, v3(0.0, 40.0, 0.0), v3(4.0, 0.0, 0.0));
        w.add_force(Force::UniformGravity { source: hill, g: v3(0.0, -G, 0.0) });
        w.add_force(everywhere(Surface::rough(0.0, 0.05)));
        w.settle();
        let views = [(w.everything(), Observer::at(World::START))];
        let books = keep_books(&mut w, steps, &views);
        assert!((w.relative(puck, hill).0.length() - 40.0).abs() < 1e-9);
        assert!(books[0].heat() > 1.0);
        books[0].energy_error() / books[0].energy_scale
    };
    converges(2, 1e-5, 200, error);
}

// ---- resting ----------------------------------------------------------------

#[test]
fn con_5_nothing_sinks_or_pulls_in_a_heap() {
    // Energy is exact for impacts. For touches that last it is as good as the
    // step, and heaps are the hardest case: under 2 % of the heat at 2 ms.
    let [coarse, fine] = [2e-3, 5e-4].map(|h| (0..6).map(|seed| heap(seed, h)).sum::<f64>() / 6.0);
    assert!(fine < coarse / 2.0, "{coarse} J, then {fine} J");
}

/// Drop eight shapes on each other, and return the energy error.
fn heap(seed: u64, h: f64) -> f64 {
    let mut r = Random::new(seed);
    let (mut w, earth, ground) = on_earth(h);
    let mut ids = vec![];
    for i in 0..8 {
        let solid = match i % 3 {
            0 => Solid::Disk { radius: r.range(0.2, 0.4) },
            1 => Solid::rectangle(r.range(0.4, 0.9), r.range(0.3, 0.6)),
            _ => Solid::regular(3 + i % 4, r.range(0.3, 0.45)),
        };
        let body = NewBody::new(&format!("b{i}"), r.range(0.5, 3.0), solid).angle(r.range(0.0, 6.0));
        ids.push(w.add(body, ground, v3(r.range(-0.5, 0.5), 1.0 + 1.2 * i as f64, 0.0), V3::ZERO));
    }
    w.add_force(everywhere(Surface { bounce: 0.3, stick: 0.6, slide: 0.4 }));
    w.settle();
    let mut books = Books::open(&w, w.everything(), World::START);
    for _ in 0..200 {
        run_checked(&mut w, (0.02 / h).round() as u64, &mut [&mut books]);
        for (k, &a) in ids.iter().enumerate() {
            for &b in ids[k + 1..].iter().chain([&earth]) {
                if let Some(gap) = w.gap(a, b, 0.01) {
                    assert!(gap > -1e-6, "seed {seed}: {} is {gap:e} into {}", w.name(a), w.name(b));
                }
            }
        }
    }
    for id in ["MOM-2", "ROT-2"] {
        holds(&books, id, 0.0);
    }
    let error = books.energy_error().abs();
    assert!(error < 0.02 * books.heat(), "{error} J of {} J", books.heat());
    error
}

fn stack(count: usize, shift: f64, h: f64) -> (World, Vec<Id>, Id) {
    let (mut w, _, ground) = on_earth(h);
    let mut ids = vec![];
    for i in 0..count {
        let place = v3(shift * i as f64, 0.25 + 0.5 * i as f64, 0.0);
        ids.push(w.add(block(&format!("b{i}"), 1.0 + (i % 3) as f64, 1.0, 0.5), ground, place, V3::ZERO));
    }
    w.add_force(everywhere(Surface::rough(0.2, 0.5)));
    w.settle();
    (w, ids, ground)
}

#[test]
fn con_6_a_stack_at_rest_stays_at_rest() {
    let (mut w, ids, ground) = stack(10, 0.0, 1e-3);
    let mover = w.add_free("mover", ground, V3::ZERO, v3(50.0, 0.0, 0.0));
    let start = w.clone();
    let views = [(w.everything(), ground.into()), (w.everything(), mover.into())];
    let mut books: Vec<Books> =
        views.iter().map(|(s, o): &(System, Observer)| Books::open(&w, s.clone(), o.clone())).collect();
    let mut refs: Vec<&mut Books> = books.iter_mut().collect();
    run_checked(&mut w, 1, &mut refs);
    let first: Vec<f64> = refs.iter().map(|b| b.heat()).collect();
    run_checked(&mut w, 2000, &mut refs);
    for &id in &ids {
        let moved = w.relative(id, ground).0 - start.relative(id, ground).0;
        // The ground curves by 2e-8 m under a block one metre wide.
        assert!(moved.length() < 3e-8, "{} moved {moved}", w.name(id));
        assert!(w.velocity(id).by(ground).value.length() < 1e-9);
        // The one who drives by sees all of them pass at the same velocity.
        assert!((w.velocity(id).by(mover).value - v3(-50.0, 0.0, 0.0)).length() < 1e-9);
    }
    for b in &books {
        holds(b, "MOM-2", 0.0);
    }
    // Settling onto the curved ground lets go of m g d with d < 3e-8 m, and
    // after that a stack that rests makes no heat at all.
    let weight: f64 = ids.iter().map(|&id| w.mass(id) * 9.83).sum();
    for (b, &first) in books.iter().zip(&first) {
        assert!((0.0..weight * 3e-8).contains(&first), "{first}");
        assert!((b.heat() - first).abs() < 1e-12, "{}", b.heat() - first);
    }
}

#[test]
fn con_6_topples_when_the_weight_passes_the_edge() {
    // Two equal blocks: the upper one falls once it sticks out by over a half.
    for (shift, falls) in [(0.49, false), (0.51, true)] {
        let (mut w, ids, ground) = stack(2, shift, 1e-3);
        run_checked(&mut w, 2000, &mut []);
        let y = w.position(ids[1]).by(ground).value.y;
        assert_eq!((y - 0.75).abs() > 1e-3, falls, "{shift}: {y}");
    }
    // It starts to turn as a rigid body about the edge does: α = g d/(k² + r²).
    let (mut w, ids, ground) = stack(2, 0.6, 1e-4);
    w.run(100);
    let (d, r2) = (0.1, 0.01 + 0.0625);
    let alpha = 9.82 * d / ((1.0 + 0.25) / 12.0 + r2);
    close(-w.angular_velocity(ids[1]).by(ground).value, alpha * 0.01, 5e-3);
}

#[test]
fn con_5_and_6_catch_deliberate_bugs() {
    let (mut w, ids, ground) = stack(3, 0.0, 1e-3);
    w.sabotage = Some(Sabotage::SoftGround);
    w.run(300);
    let sunk = 0.25 - w.position(ids[0]).by(ground).value.y;
    assert!(sunk > 1e-2, "{sunk}");

    // A ball thrown up from the ground should leave it.
    let mut w = space(1e-3);
    let table = w.add_free("table", World::START, V3::ZERO, V3::ZERO);
    let ball = w.add(disk("ball", 0.5, 0.1), table, v3(0.0, 0.1, 0.0), v3(0.0, 1.0, 0.0));
    w.add_force(Force::Floor { anchor: table, normal: V3::Y, surface: Surface::smooth(0.5) });
    w.add_force(Force::UniformGravity { source: table, g: v3(0.0, -G, 0.0) });
    let mut good = w.clone();
    assert!(!breaks(&mut good, 50, "CON-5"));
    assert!(good.position(ball).by(table).value.y > 0.12);
    w.sabotage = Some(Sabotage::Sticky);
    assert!(breaks(&mut w, 50, "CON-5"));
}

#[test]
fn contact_replays_exactly_from_any_save() {
    let (mut w, ..) = stack(4, 0.15, 1e-3);
    w.run(333);
    let mut again = World::restore(&w.save()).unwrap();
    // The public way: a rebuilt scene with the exact values put back.
    let (mut rebuilt, ..) = stack(4, 0.15, 1e-3);
    for id in w.anchors() {
        rebuilt.set_exact(id, w.exact(id));
    }
    rebuilt.set_exact_grips(w.exact_grips().to_vec());
    rebuilt.set_step_number(w.step_number());
    for x in [&mut w, &mut again, &mut rebuilt] {
        x.run(500);
    }
    assert_eq!(w.digest(), again.digest());
    assert_eq!(w.digest(), rebuilt.digest());
}

#[test]
fn any_inertial_solver_frame_gives_the_same_contacts() {
    let (mut w, ids, ground) = stack(3, 0.3, 1e-3);
    let mut other = w.clone();
    other.boost(v3(20.0, -11.0, 0.0));
    w.run(800);
    other.run(800);
    for &id in &ids {
        let d = w.relative(id, ground).0 - other.relative(id, ground).0;
        assert!(d.length() < 1e-7, "{d}");
    }
    let all = Anchor::CentreOfMass(w.everything());
    assert!(w.momentum(all.clone()).by(Observer::centre_of_mass(w.everything())).value.length() < 1e-6);
}
