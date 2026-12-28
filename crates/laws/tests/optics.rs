//! Stage 12: OPT-1 to OPT-12, on rays, on wavelets and on Maxwell's equations.
//! The laws of whole set-ups on the optical table are in `table.rs`.

use fs_core::constants::NATURE;
use fs_core::math::{TAU, atan, cos, turn};
use fs_core::{Random, V3, v3};
use fs_laws::harness::close;
use fs_laws::{
    State, Verdict, check_bench, check_film, check_flat, check_focus, check_mirror, check_round, check_row,
    check_slits, far_behind, spot,
};
use fs_optics::bench::angle_to;
use fs_optics::flat::{Filling, Flat, Glow};
use fs_optics::moving::Beam;
use fs_optics::{
    AIR, Bench, Colour, Fans, Film, Filter, GLASSES, Kind, Polar, Round, Row, Sabotage, Slits, Thing,
};

const GREEN: f64 = 555e-9;
const DEGREE: f64 = TAU / 360.0;
const UM: f64 = 1e-6;

#[track_caller]
fn is(all: &[Verdict], id: &str, state: State) {
    let v = all.iter().find(|v| v.law.id == id).unwrap_or_else(|| panic!("{id} was not checked"));
    assert_eq!(v.state(), state, "{id}: {v:?}");
}

fn lamp(fan: Fans, colour: Colour, polar: Polar) -> Kind {
    Kind::Lamp { colour, polar, fan }
}

fn laser(x: f64, y: f64, angle: f64) -> Thing {
    Thing::new(lamp(Fans::One, Colour::One(GREEN), Polar::Mixed), x, y).turned(angle)
}

fn block(size: [f64; 2]) -> Thing {
    Thing::new(Kind::Block { size, glass: GLASSES[0] }, 0.0, 0.0)
}

fn laws(bench: &Bench) -> Vec<Verdict> {
    check_bench(bench, &bench.trace())
}

fn anything(dice: &mut Random) -> Thing {
    let glass = GLASSES[dice.range(0.0, 3.999) as usize];
    let high = dice.range(0.03, 0.15);
    let bend = |dice: &mut Random| dice.range(-0.8, 0.8) / high;
    let kind = match dice.range(0.0, 7.0) as usize {
        0 => Kind::Block { size: [dice.range(0.02, 0.3), dice.range(0.02, 0.3)], glass },
        1 => Kind::Prism { side: dice.range(0.05, 0.3), glass },
        2 => Kind::Half { radius: high, glass },
        3 | 4 => Kind::Lens { bends: [bend(dice), bend(dice)], high, glass },
        5 => Kind::Mirror { bend: bend(dice), high },
        _ => Kind::Stop { high },
    };
    let at = dice.flat(0.4);
    Thing::new(kind, at.x, at.y).turned(dice.range(0.0, TAU))
}

fn random_bench(dice: &mut Random) -> Bench {
    let spread = lamp(Fans::Spread { half: 0.4, count: 5 }, Colour::White, Polar::Mixed);
    let level = lamp(Fans::Level { width: 0.1, count: 3 }, Colour::One(480e-9), Polar::Along);
    let mut things = vec![Thing::new(spread, -0.6, 0.0), Thing::new(level, 0.0, 0.6).turned(-TAU / 4.0)];
    things.extend((0..6).map(|_| anything(dice)));
    Bench::new(1.0, things)
}

// ---- surfaces

#[test]
fn opt_1_2_3_4_12_hold_on_random_benches() {
    let mut dice = Random::new(34);
    let mut hits = 0;
    let mut seen = vec![];
    for _ in 0..60 {
        let bench = random_bench(&mut dice);
        let trace = bench.trace();
        hits += trace.hits.len();
        for v in check_bench(&bench, &trace) {
            assert_ne!(v.state(), State::Broken, "{v:?}\n{:#?}", bench.things);
            if v.law.id != "OPT-5" {
                assert_eq!(v.state(), State::Holds);
            }
            seen.push(v.law.id);
        }
    }
    assert!(hits > 5000, "{hits}");
    for id in ["OPT-1", "OPT-2", "OPT-3", "OPT-4", "OPT-5", "OPT-12"] {
        assert!(seen.contains(&id), "{id}");
    }
}

#[test]
fn sabotage_is_caught() {
    let caught = |sabotage, id: &str| {
        let mut bench = Bench::new(1.0, vec![laser(-0.5, 0.3, -0.6), block([0.2, 0.6])]);
        is(&laws(&bench), id, State::Holds);
        bench.sabotage = Some(sabotage);
        is(&laws(&bench), id, State::Broken);
    };
    caught(Sabotage::Tilted, "OPT-1");
    caught(Sabotage::SmallAngles, "OPT-2");
    caught(Sabotage::NarrowBeam, "OPT-4");
}

#[test]
fn opt_1_fails_for_a_moving_mirror_as_einstein_said() {
    let normal = v3(-1.0, 0.0, 0.0);
    for beta in [-0.3, -1e-3, 0.0, 0.2, 0.8] {
        for angle in [0.1, 0.5, 0.9] {
            let came = Beam { way: turn(V3::X, angle), frequency: 5e14 };
            let back = came.off_mirror(normal, beta);
            let v = check_mirror(came, back, normal, beta);
            let state = if beta == 0.0 { State::Holds } else { State::FailsAsPredicted };
            // At -0.3 and a flat angle the light would never catch the mirror.
            if cos(angle) > -beta {
                assert_eq!(v.state(), state, "{beta} {angle} {v:?}");
                assert_eq!(back.frequency > came.frequency * (1.0 + 1e-9), beta > 0.0);
            }
        }
    }
    // The one who moves with the mirror finds the plain law.
    let (came, beta) = (Beam { way: turn(V3::X, 0.5), frequency: 5e14 }, 0.6);
    let own = |b: Beam| b.seen_by(normal * beta);
    let v = check_mirror(own(came), own(came.off_mirror(normal, beta)), normal, 0.0);
    assert_eq!(v.state(), State::Holds, "{v:?}");
}

#[test]
fn opt_3_light_is_trapped_only_past_the_critical_angle() {
    // Into the round side of half a disc, and onto its flat side from within.
    let passes = |angle: f64| {
        let half = Thing::new(Kind::Half { radius: 0.2, glass: GLASSES[0] }, 0.0, 0.0);
        let from = turn(v3(0.5, 0.0, 0.0), angle);
        let bench = Bench::new(1.0, vec![half, laser(from.x, from.y, angle + TAU / 2.0)]);
        is(&laws(&bench), "OPT-3", State::Holds);
        let trace = bench.trace();
        trace.hits[1].passed[0] > 0.0
    };
    let critical = fs_core::math::asin(AIR / GLASSES[0].index(GREEN));
    assert!(passes(critical - 1e-5) && !passes(critical + 1e-5));
    close(critical / DEGREE, 41.2, 0.002);
}

#[test]
fn opt_12_the_glare_is_gone_at_one_angle() {
    let glare = |polar, angle: f64| {
        let water = Kind::Block { size: [2.0, 0.4], glass: GLASSES[1] };
        let from = v3(-0.5 * fs_core::math::sin(angle), 0.5 * cos(angle), 0.0);
        let beam =
            Thing::new(lamp(Fans::One, Colour::One(GREEN), polar), from.x, from.y).turned(angle - TAU / 4.0);
        let hit = Bench::new(1.0, vec![beam, Thing::new(water, 0.0, -0.2)]).trace().hits[0];
        hit.reflected[0] + hit.reflected[1]
    };
    let brewster = atan(GLASSES[1].index(GREEN) / AIR);
    close(brewster / DEGREE, 53.1, 0.002);
    assert!(glare(Polar::Along, brewster) < 1e-25);
    assert!(glare(Polar::Along, brewster + 0.2) > 1e-3);
    assert!(glare(Polar::Across, brewster) > 0.05);
}

// ---- images

fn image(kind: Kind, object: f64, half: f64, from_left: bool) -> (Bench, Verdict) {
    let lamp = lamp(Fans::Spread { half, count: 9 }, Colour::One(GREEN), Polar::Mixed);
    let side = if from_left { -1.0 } else { 1.0 };
    let angle = if from_left { 0.0 } else { TAU / 2.0 };
    // Moved and turned, which must not matter.
    let move_it = |t: Thing| Thing { at: turn(t.at, 0.7) + v3(0.3, 0.1, 0.0), angle: t.angle + 0.7, ..t };
    let things = vec![Thing::new(lamp, side * object, 0.0).turned(angle), Thing::new(kind, 0.0, 0.0)];
    let bench = Bench::new(1.0, things.into_iter().map(move_it).collect());
    let v = laws(&bench).into_iter().find(|v| v.law.id == "OPT-5").expect("an image");
    (bench, v)
}

const GLASS: fs_optics::Material = GLASSES[0];

#[test]
fn opt_5_holds_near_the_axis() {
    let lens = |a, b| Kind::Lens { bends: [a, b], high: 0.03, glass: GLASS };
    for kind in [
        lens(4.0, 4.0),
        lens(6.0, 0.0),
        lens(0.0, 6.0),
        lens(-4.0, -4.0),
        Kind::Mirror { bend: 2.5, high: 0.1 },
        Kind::Mirror { bend: -2.5, high: 0.1 },
    ] {
        for object in [0.12, 0.5, 1.5] {
            for from_left in [true, false] {
                let (_, v) = image(kind, object, 0.02 / object.max(1.0), from_left);
                assert_eq!(v.state(), State::Holds, "{kind:?} {object} {from_left} {v:?}");
            }
        }
    }
}

#[test]
fn opt_5_fails_by_the_blur_far_from_the_axis() {
    let hollow = Kind::Mirror { bend: 2.0, high: 0.16 };
    let thick = Kind::Lens { bends: [7.0, 7.0], high: 0.08, glass: GLASS };
    for (kind, object, half) in [(hollow, 4.0, 0.0355), (thick, 2.0, 0.002)] {
        let (_, v) = image(kind, object, half, true);
        assert_eq!(v.state(), State::FailsAsPredicted, "{kind:?} {v:?}");
    }
}

/// The third-order formula is right: its error falls four times when the
/// height is halved. The lens is so thin that its thickness hardly counts.
#[test]
fn the_blur_of_a_lens_grows_as_theory_says() {
    for (bends, object) in [([3.0, 1.0], 0.9), ([0.0, 4.0], 1.7), ([4.0, 0.0], 1.7), ([5.0, -1.5], 0.3)] {
        for from_left in [true, false] {
            let kind = Kind::Lens { bends, high: 0.021, glass: GLASS };
            let (bench, _) = image(kind, object, 0.01, from_left);
            let f = bench.focuses(&bench.trace())[0];
            let near = bench.seen(&f, 1e-4).unwrap().inverse;
            let off = |high: f64| bench.seen(&f, high).unwrap().inverse - near;
            close(off(0.02), f.blur(&kind, 0.02), 0.06);
            close(off(0.01) / off(0.02), 0.25, 0.01);
        }
    }
    let kind = Kind::Mirror { bend: 1.0, high: 0.1 };
    let (bench, _) = image(kind, 3.0, 0.03, true);
    let f = bench.focuses(&bench.trace())[0];
    let gap = bench.seen(&f, 0.04).unwrap().inverse - f.thin();
    close(gap, f.blur(&kind, 0.04), 0.02);
}

/// Fermat: every way from a point to its image takes the same time.
#[test]
fn light_reaches_an_image_all_at_once() {
    // An ellipse would be exact. A shallow mirror is close.
    let (bench, _) = image(Kind::Mirror { bend: 1.0, high: 0.1 }, 1.0, 0.05, true);
    let trace = bench.trace();
    let times: Vec<f64> = trace.rays.iter().filter(|r| r.depth == 1).map(|r| r.start).collect();
    assert_eq!(times.len(), 9);
    times.iter().for_each(|t| close(*t, times[0], 1e-12));
}

// ---- openings

/// A wall with slits on the grid, run until its light has settled.
fn slits_on_grid(slits: Slits, wave: f64, cell: f64) -> (Flat, usize) {
    let cells = [18.0 * UM / cell, 12.0 * UM / cell].map(|n| n as usize);
    let glow = Glow { at: 2.2 * UM, wave, peak: 1.0 };
    let mut flat = Flat::new(cells, cell, (1.5 * UM / cell) as usize, glow);
    let (middle, wall) = (flat.size().y / 2.0, 4.0 * UM);
    flat.fill(|r| {
        let solid = (r.x - wall).abs() < 0.1 * UM && !slits.open(r.y - middle);
        if solid { Filling::Metal } else { Filling::Clear(1.0) }
    });
    let watched = flat.watch(wall + 0.3 * UM);
    flat.run((27.0 * UM / NATURE.c / flat.step_size()) as u64);
    (flat, watched)
}

#[test]
fn opt_6_and_7_hold_for_maxwells_equations() {
    for (count, width, apart, wave) in
        [(2, 0.8, 2.4, 0.6), (2, 1.0, 3.0, 0.45), (3, 0.6, 2.0, 0.7), (1, 3.0, 3.0, 0.6)]
    {
        let slits = Slits { count, width: width * UM, apart: apart * UM };
        let (flat, watched) = slits_on_grid(slits, wave * UM, 0.05 * UM);
        let all = check_slits(&slits, wave * UM, None, far_behind(&flat, watched));
        is(&all, if count == 1 { "OPT-7" } else { "OPT-6" }, State::Holds);
        // A pattern for another wavelength is caught.
        let all = check_slits(&slits, 1.25 * wave * UM, None, far_behind(&flat, watched));
        is(&all, if count == 1 { "OPT-7" } else { "OPT-6" }, State::Broken);
        let books = check_flat(&flat);
        is(&books, "MAG-2", State::Holds);
        is(&books, "MAG-6", State::Holds);
    }
}

#[test]
fn mag_6_holds_while_a_shutter_opens_and_closes() {
    // As high as the grid, so it also closes inside the layers at the top and
    // bottom.
    let glow = Glow { at: 1.2 * UM, wave: 0.6 * UM, peak: 1.0 };
    let mut flat = Flat::new([120, 80], 0.05 * UM, 15, glow);
    let mut dice = Random::new(7);
    for _ in 0..60 {
        flat.shutter(50..53, (0..80).map(|_| dice.range(-0.5, 1.5).clamp(0.0, 1.0)).collect());
        flat.run(10);
    }
    let through = flat.brightness();
    assert!(through[90 + 120 * 40] > 1e-3);
    let books = check_flat(&flat);
    is(&books, "MAG-2", State::Holds);
    is(&books, "MAG-6", State::Holds);
}

#[test]
fn brightness_of_steady_light_is_steady_and_agrees_with_its_swing() {
    let glow = Glow { at: 1.2 * UM, wave: 0.6 * UM, peak: 1.0 };
    let mut flat = Flat::new([160, 160], 0.05 * UM, 25, glow);
    let watched = flat.watch(90.0 * 0.05 * UM);
    flat.run(900);
    let before = flat.brightness();
    for _ in 0..12 {
        flat.step();
        let bright = flat.brightness();
        for (j, [a, b]) in flat.swing(watched).into_iter().enumerate().skip(30).take(100) {
            let here = bright[90 + 160 * j];
            assert!((here - before[90 + 160 * j]).abs() < 0.01, "{j}: {here}");
            assert!((here - (a * a + b * b)).abs() < 0.01, "{j}: {here}");
        }
    }
}

#[test]
fn mag_6_catches_light_that_runs_too_fast_one_way() {
    let mut flat = Flat::new([80, 60], 0.05 * UM, 15, Glow { at: 1.2 * UM, wave: 0.6 * UM, peak: 1.0 });
    flat.sabotage = true;
    flat.run(200);
    is(&check_flat(&flat), "MAG-6", State::Broken);
}

#[test]
fn wavelets_agree_with_maxwells_equations() {
    let slits = Slits { count: 2, width: 0.8 * UM, apart: 2.4 * UM };
    let wave = 0.6 * UM;
    let (flat, watched) = slits_on_grid(slits, wave, 0.05 * UM);
    let grid = far_behind(&flat, watched);
    for i in 0..=30 {
        let sin = f64::from(i) * 0.01;
        let gap = grid(sin) / grid(0.0) - slits.far(sin, wave);
        assert!(gap.abs() < 0.2, "{sin}: {gap}");
    }
}

#[test]
fn opt_6_and_7_near_and_far() {
    let two = Slits { count: 2, width: 20.0 * UM, apart: 200.0 * UM };
    let wave = 0.6 * UM;
    let on = |slits: Slits, screen: f64| {
        let pattern = move |s: f64| slits.near(screen, screen * s / (1.0 - s * s).sqrt(), wave);
        check_slits(&slits, wave, Some(screen), pattern)
    };
    is(&on(two, 1.0), "OPT-6", State::Holds);
    // Wide apart and close to the screen, the paths are not side by side.
    let wide = Slits { count: 2, width: 1.0 * UM, apart: 20.0 * UM };
    let screen = 20.0 * UM;
    let pattern = move |s: f64| wide.near(screen, screen * s / (1.0 - s * s).sqrt(), wave);
    is(&check_slits(&wide, wave, Some(screen), pattern), "OPT-6", State::FailsAsPredicted);
    let one = Slits { count: 1, width: 100.0 * UM, apart: 0.0 };
    is(&on(one, 1.0), "OPT-7", State::Holds);
    is(&on(one, 0.05), "OPT-7", State::FailsAsPredicted);
}

#[test]
fn opt_8_round_openings_and_slits() {
    for (diameter, wave) in [(0.005, GREEN), (2.4, 700e-9), (100.0, 0.21)] {
        let round = Round { diameter };
        assert_eq!(check_round(&round, wave).state(), State::Holds);
        // At Rayleigh's limit the middle is a quarter fainter; nearer, it is not.
        let limit = 1.22 * wave / diameter;
        close(round.dip(limit, wave), 0.735, 0.01);
        close(round.dip(0.5 * limit, wave), 1.0, 1e-9);
    }
    let slit = Slits { count: 1, width: 1e-4, apart: 0.0 };
    close(slit.first_dark(GREEN) * 1e-4 / GREEN, 1.0, 1e-4);
}

// ---- filters and films

#[test]
fn opt_9_holds_for_one_direction_and_halves_the_rest() {
    let mut dice = Random::new(37);
    for _ in 0..40 {
        let mut filter = |at| Filter { at, angle: dice.range(0.0, TAU) };
        let filters = vec![filter(1.0), filter(2.0), filter(3.0)];
        is(&check_row(&Row::new(1.0, Some(0.3), filters.clone(), 40)), "OPT-9", State::Holds);
        is(&check_row(&Row::new(1.0, None, filters[..1].to_vec(), 40)), "OPT-9", State::FailsAsPredicted);
        is(&check_row(&Row::new(1.0, None, filters, 40)), "OPT-9", State::Holds);
    }
}

/// The field itself, squared and averaged, agrees with the averages.
#[test]
fn filters_do_to_the_field_what_the_law_says() {
    for laser in [None, Some(0.2)] {
        let filters = [0.0, 0.7, 1.3].map(|a| Filter { at: 1.0 + a, angle: a }).to_vec();
        let mut row = Row::new(1.0, laser, filters, 20);
        let places = [0.5, 1.5, 2.0, 3.0];
        let mut sums = [0.0; 4];
        // The tones come back to where they were after 1000/12 swings, twice.
        let steps = 20 * 500;
        for _ in 0..steps {
            row.step();
            places.iter().zip(&mut sums).for_each(|(&x, s)| *s += row.field(x).length_squared());
        }
        for (sum, mean) in sums.iter().zip(row.means()) {
            close(sum / f64::from(steps), mean.total(), 0.02);
        }
    }
}

#[test]
fn opt_11_soap_and_coatings() {
    let soap = Film { above: 1.0, film: 1.33, below: 1.0 };
    let coating = Film { above: 1.0, film: 1.38, below: 1.52 };
    for wave in [450e-9, GREEN, 650e-9] {
        assert_eq!(check_film(&soap, wave).state(), State::Holds);
        assert_eq!(check_film(&coating, wave).state(), State::FailsAsPredicted);
        // Next to nothing thick, a soap film is black.
        assert!(soap.reflected(1e-9, wave, 1.0) < 1e-3);
        // A quarter wave of coating takes the glare off a lens.
        let bare = coating.reflected(0.0, wave, 1.0);
        assert!(coating.reflected(wave / 4.0 / 1.38, wave, 1.0) < 0.4 * bare);
    }
}

// ---- rays and waves

/// Light through a lens in a wall, on the grid. Everything is `scale` times as
/// large as the usual lens, while the wavelength stays.
fn lens_on_grid(scale: f64) -> (Flat, usize, f64, f64) {
    let (cell, wave) = (0.06 * UM, 0.6 * UM);
    let (high, far) = (2.0 * UM * scale, 8.0 * UM * scale);
    let lens = Kind::Lens { bends: [0.215 / UM / scale, 0.0], high, glass: GLASSES[0] };
    let size = [4.0 * UM + 1.15 * far + 1.5 * UM, 2.0 * high + 6.0 * UM];
    let mut flat =
        Flat::new(size.map(|s| (s / cell) as usize), cell, 25, Glow { at: 1.9 * UM, wave, peak: 1.0 });
    let middle = v3(4.0 * UM, flat.size().y / 2.0, 0.0);
    let beam = Fans::Level { width: high, count: 5 };
    let lamp = Thing::new(lamp(beam, Colour::One(wave), Polar::Across), -3.0 * UM, 0.0);
    let bench = Bench::new(1e-5, vec![lamp, Thing::new(lens, 0.0, 0.0)]);
    flat.fill(|r| {
        let r = r - middle;
        let solid = r.x.abs() < 0.1 * UM && r.y.abs() > high;
        if solid { Filling::Metal } else { Filling::Clear(bench.index_at(r, wave) / AIR) }
    });
    // Where the rays meet.
    let trace = bench.trace();
    let last = |r: &&fs_optics::Ray| r.leaves && r.depth == 2 && r.way.y < -1e-3 && r.way.x > 0.0;
    let ray = trace.rays.iter().rfind(last).unwrap();
    let meet = ray.from.x - ray.from.y * ray.way.x / ray.way.y;
    close(meet, far, 0.15);
    let watched = flat.watch(middle.x + meet);
    flat.run((1.5 * size[0] / NATURE.c / flat.step_size()) as u64);
    (flat, watched, 2.0 * high, meet)
}

#[test]
fn opt_10_waves_come_closer_to_rays_as_things_grow() {
    let part = |scale: f64, state: State| {
        let (flat, watched, opening, far) = lens_on_grid(scale);
        let v = check_focus(&flat, watched, opening, far).unwrap();
        assert_eq!(v.state(), state, "{v:?}");
        spot(&flat, watched).unwrap() / opening
    };
    let small = part(1.0, State::FailsAsPredicted);
    let large = part(3.0, State::Holds);
    // In proportion to λ/D.
    close(small / large, 3.0, 0.15);
}

/// Snell's law is nowhere in the grid. A prism on it turns light as it turns
/// rays.
#[test]
fn opt_2_waves_bend_as_rays_do() {
    let wave = 0.6 * UM;
    let turned = |cell: f64| {
        let cells = [12.0 * UM / cell, 14.0 * UM / cell].map(|n| n as usize);
        let glow = Glow { at: 2.0 * UM, wave, peak: 1.0 };
        let mut flat = Flat::new(cells, cell, (1.5 * UM / cell) as usize, glow);
        let (middle, wall, lean) = (flat.size().y / 2.0, 3.0 * UM, fs_core::math::tan(0.35));
        flat.fill(|r| {
            let y = r.y - middle;
            let glass = r.x > wall && r.x < wall + 2.0 * UM + y * lean;
            if (r.x - wall).abs() < 0.1 * UM && y.abs() > 3.5 * UM {
                Filling::Metal
            } else if glass {
                Filling::Clear(1.5)
            } else {
                Filling::Clear(1.0)
            }
        });
        let watched = flat.watch(8.0 * UM);
        flat.run((24.0 * UM / NATURE.c / flat.step_size()) as u64);
        let far = far_behind(&flat, watched);
        let best =
            (-600..=600).max_by(|&a, &b| far(f64::from(a) * 1e-3).total_cmp(&far(f64::from(b) * 1e-3)));
        fs_core::math::asin(f64::from(best.unwrap()) * 1e-3).abs()
    };
    let snell = fs_core::math::asin(1.5 * fs_core::math::sin(0.35)) - 0.35;
    let off = |cell: f64| turned(cell * UM) - snell;
    let (rough, fine) = (off(0.05), off(0.03));
    assert!(fine.abs() < 0.02 * snell && rough / fine > 2.0, "{rough} {fine}");
}

/// Rays lie in one plane with the line square to the surface, on either side.
#[test]
fn angles_are_what_a_protractor_shows() {
    let trace = Bench::new(1.0, vec![laser(-0.5, 0.0, 0.0), block([0.2, 0.8]).turned(0.5)]).trace();
    close(angle_to(trace.rays[0].way, trace.hits[0].normal), 0.5, 1e-12);
}

/// What the thin formula leaves out is never underrated.
#[test]
fn the_doubt_about_an_image_is_large_enough() {
    let mut dice = Random::new(1);
    let mut images = 0;
    for i in 0..12_000 {
        let high = dice.range(0.02, 0.15);
        let mut bend = || dice.range(-0.8, 0.8) / high;
        let kind = if i % 3 == 0 {
            Kind::Mirror { bend: bend(), high }
        } else {
            Kind::Lens { bends: [bend(), bend()], high, glass: GLASS }
        };
        let object = dice.range(0.05, 2.0);
        let half = dice.range(0.1, 1.0) * high / object;
        let lamp = lamp(Fans::Spread { half, count: 9 }, Colour::One(GREEN), Polar::Mixed);
        let y = dice.range(-0.1, 0.1) * object;
        let things = vec![Thing::new(lamp, -object, y).turned(-atan(y / object)), Thing::new(kind, 0.0, 0.0)];
        let bench = Bench::new(1.0, things);
        let Some(&f) = bench.focuses(&bench.trace()).first() else { continue };
        let (Some(seen), doubt) = (bench.seen(&f, f.lit), f.doubt(&kind, f.lit)) else { continue };
        if doubt < 0.25 * (f.power.abs() + 1.0 / f.object) {
            images += 1;
            let off = seen.inverse - f.thin() - f.thickness(&kind) - f.blur(&kind, f.lit);
            assert!(off.abs() < doubt, "{off} {doubt} {f:?} {kind:?}");
        }
    }
    assert!(images > 5000, "{images}");
}
