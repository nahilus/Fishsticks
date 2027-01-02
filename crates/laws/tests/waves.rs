//! OSC-5 and the wave laws. See docs/laws/oscillations-waves.md.

use fs_core::math::{PI, TAU, asin, cos, exp, sin};
use fs_core::{Random, Spacetime, V3, v3};
use fs_laws::harness::{close, converges};
use fs_laws::waves::{LineBooks, RoomBooks, check_driven, resonance, steady_amplitude};
use fs_laws::{State, Verdict};
use fs_waves::{Air, Buzzer, Driven, End, Line, Pocket, Room, Sabotage, Shake, Sheet, Speaker, Wall};

fn pick(all: &[Verdict], id: &str) -> Verdict {
    all.iter().find(|v| v.law.id == id).unwrap_or_else(|| panic!("{id} is not checked here")).clone()
}

#[track_caller]
fn is(all: &[Verdict], id: &str, state: State) {
    let v = pick(all, id);
    assert_eq!(v.state(), state, "{id}: {v:?}");
    if state == State::FailsAsPredicted {
        assert!(v.failure() > 10.0 * v.tolerance, "{id} barely fails: {v:?}");
    }
}

// ---- OSC-5 --------------------------------------------------------------------

/// 1 kg on 39.5 N/m: one swing in a second.
fn driven(b: f64, frequency: f64, steps: u32) -> Driven {
    Driven::new(1.0, TAU * TAU, b, 1.0, frequency, 1.0 / f64::from(steps))
}

fn run(d: &Driven, seconds: f64) -> Driven {
    let mut d = d.clone();
    let end = (seconds / d.step_size()).round() as u64;
    (0..end).for_each(|_| d.step());
    d
}

/// The largest distance reached in the last swing.
fn measured_amplitude(b: f64, frequency: f64) -> f64 {
    let mut d = run(&driven(b, frequency, 400), 24.0 / b);
    let steps = (1.0 / frequency / d.step_size()).ceil() as usize;
    let far = (0..steps).map(|_| {
        d.step();
        d.x().abs()
    });
    far.fold(0.0, f64::max)
}

#[test]
fn osc_5_the_largest_swing_is_at_the_predicted_frequency() {
    for b in [0.8, 2.0, 4.0] {
        let best = resonance(1.0, TAU * TAU, b).unwrap();
        let a = |f| measured_amplitude(b, f);
        let peak = a(best);
        close(peak, steady_amplitude(&driven(b, best, 400)), 2e-4);
        // A parabola through three points around it has its top at `best`.
        let d = 0.04;
        let (low, high) = (a(best - d), a(best + d));
        assert!(low < peak && high < peak);
        let top = best + d / 2.0 * (low - high) / (low - 2.0 * peak + high);
        close(top, best, 4e-3);
        // Not at the natural frequency, unless there is no drag.
        assert!((top - 1.0).abs() > 0.5 * (best - 1.0).abs());
    }
    assert_eq!(resonance(1.0, TAU * TAU, 9.0), None);
}

#[test]
fn osc_5_the_start_adds_what_theory_says_until_it_has_died_away() {
    // Weak, critical and strong drag.
    for b in [0.8, 2.0 * TAU, 30.0] {
        let start = driven(b, 0.8, 400).from(0.05, -0.3);
        is(&check_driven(&start, &run(&start, 0.2), 1e-3), "OSC-5", State::FailsAsPredicted);
        let late = check_driven(&start, &run(&start, 30.0), 1e-3);
        is(&late, "OSC-5", State::Holds);
        is(&late, "ENE-1", State::Holds);
        is(&late, "ENE-2", State::FailsAsPredicted);
    }
}

#[test]
fn osc_5_converges() {
    let error = |n: u64| {
        let start = driven(1.0, 0.9, n as u32);
        let v = pick(&check_driven(&start, &run(&start, 40.0), 1e-3), "OSC-5");
        v.residual()
    };
    converges(2, 1e-4, 100, error);
}

#[test]
fn osc_5_notices_bugs() {
    let start = driven(1.0, 0.9, 400);
    let after = |bug| {
        let mut d = start.clone();
        d.sabotage = Some(bug);
        check_driven(&start, &run(&d, 30.0), 1e-3)
    };
    is(&after(Sabotage::WrongPull), "OSC-5", State::Broken);
    is(&after(Sabotage::LostHeat), "ENE-1", State::Broken);
}

#[test]
fn osc_5_on_random_scenes() {
    let mut r = Random::new(15);
    for _ in 0..30 {
        let (m, own) = (r.range(0.1, 5.0), r.range(0.5, 2.0));
        let b = m * r.range(0.5, 6.0);
        let k = m * TAU * TAU * own * own;
        let start = Driven::new(m, k, b, r.range(0.1, 9.0), r.range(0.3, 3.0), 1e-3);
        for seconds in [0.5, 60.0] {
            for v in check_driven(&start, &run(&start, seconds), 1e-3) {
                assert_ne!(v.state(), State::Broken, "{v:?}");
            }
        }
    }
}

// ---- strings ------------------------------------------------------------------

const TENSION: f64 = 1.6;
const WEIGHT: f64 = 0.1;

fn string(cells: usize) -> Line {
    Line::new(4.0, cells, 0.5, |_| WEIGHT, |_| TENSION)
}

fn bump(x: f64, middle: f64, wide: f64) -> f64 {
    exp(-(x - middle) * (x - middle) / (2.0 * wide * wide))
}

/// A bump that moves to the right at v.
fn moving(l: Line, middle: f64, wide: f64, v: f64) -> Line {
    let slope = move |x: f64| -(x - middle) / (wide * wide) * bump(x, middle, wide);
    l.shaped(|x| 0.1 * bump(x, middle, wide), |x| -v * 0.1 * slope(x))
}

fn go(l: &mut Line, seconds: f64) {
    let steps = (seconds / l.step_size()).round() as u64;
    (0..steps).for_each(|_| l.step());
}

fn follow(l: &mut Line, seconds: f64) -> Vec<Verdict> {
    let mut books = LineBooks::open(l);
    let steps = (seconds / l.step_size()).round() as u64;
    for _ in 0..steps {
        l.step();
        books.enter(l);
    }
    books.check(l, 1e-3)
}

fn crest(l: &Line) -> f64 {
    let top = (1..l.cells()).max_by(|&a, &b| l.y()[a].abs().total_cmp(&l.y()[b].abs())).unwrap();
    let (a, b, c) = (l.y()[top - 1], l.y()[top], l.y()[top + 1]);
    l.x(top) + l.dx() / 2.0 * (a - c) / (a - 2.0 * b + c)
}

/// Speed of the crest for someone who moves along the string at `by`.
fn crest_speed(mut l: Line, by: f64) -> f64 {
    let (from, t) = (crest(&l), l.time());
    go(&mut l, 0.5);
    let passed = l.time() - t;
    (crest(&l) - by * passed - from) / passed
}

#[test]
fn wav_1_a_crest_moves_at_root_t_over_mu_relative_to_the_string() {
    let v = (TENSION / WEIGHT).sqrt();
    close(crest_speed(moving(string(400), 1.0, 0.2, v), 0.0), v, 1e-3);
    // Someone who walks along sees it go slower by their own speed.
    close(crest_speed(moving(string(400), 1.0, 0.2, v), 1.5), v - 1.5, 2e-3);
    let error = |n: u64| crest_speed(moving(string(n as usize), 1.0, 0.2, v), 0.0) - v;
    converges(2, 5e-3, 200, error);
    // Sound in a pipe of 0.01 m², the same equation with other letters.
    let air = Air::USUAL;
    let sound = air.speed();
    close(sound, 343.0, 2e-3);
    let mut pipe = Line::new(4.0, 400, 0.5, |_| air.density * 0.01, |_| air.bulk * 0.01);
    pipe = moving(pipe, 1.0, 0.2, sound);
    let from = crest(&pipe);
    go(&mut pipe, 5e-3);
    close((crest(&pipe) - from) / pipe.time(), sound, 1e-3);
}

/// Out of scope: a wave of few cells is slow by the amount the grid predicts.
#[test]
fn wav_1_short_waves_lag_on_the_grid_as_predicted() {
    for halves in [100.0, 200.0, 300.0] {
        let k = halves * PI / 4.0;
        let mut l = string(400).shaped(|x| 0.01 * sin(k * x), |_| 0.0);
        let courant = 0.5;
        let grid = 2.0 / l.step_size() * asin(courant * sin(k * l.dx() / 2.0));
        let quarter = l.cells() / 400 * 2 + 1;
        let start = l.y()[quarter];
        let steps = 4000;
        // Count whole swings by the turning of (y, u/ω).
        let (mut angle, mut last) = (0.0, (start, 0.0));
        for _ in 0..steps {
            l.step();
            // With steps, u is smaller than ω y by cos(ωh/2).
            let u = l.u(quarter)
                / cos(grid * l.step_size() / 2.0)
                / (2.0 / l.step_size())
                / fs_core::math::tan(grid * l.step_size() / 2.0)
                * cos(grid * l.step_size() / 2.0);
            let now = (l.y()[quarter], -u);
            angle += fs_core::math::atan2(last.0 * now.1 - last.1 * now.0, last.0 * now.0 + last.1 * now.1);
            last = now;
        }
        let found = angle.abs() / l.time();
        close(found, grid, 1e-3);
        let true_w = k * 4.0;
        assert!(1.0 - found / true_w > 1e-2, "the lag shows: {found} against {true_w}");
    }
}

#[test]
fn wav_laws_hold_on_a_string_with_every_kind_of_end() {
    let v = 4.0;
    for (a, b) in [
        (End::Fixed, End::Fixed),
        (End::Fixed, End::Free),
        (End::Free, End::Fixed),
        (End::Free, End::Free),
        (End::Fixed, End::Open),
        (End::Open, End::Free),
    ] {
        // Not a whole number of trips, or the pulse has gone left as long as right.
        let found = follow(&mut moving(string(400).ends(a, b), 1.0, 0.2, v), 2.6);
        for id in ["WAV-1", "WAV-2", "WAV-3", "ENE-1"] {
            is(&found, id, State::Holds);
        }
        if a != End::Open && b != End::Open {
            is(&found, "WAV-5", State::Holds);
        }
    }
}

#[test]
fn wav_2_fails_by_the_predicted_amount_when_the_string_stretches() {
    // A stiff string: a large swing stretches it, which pulls harder. To first
    // order its frequency rises by the part (9/64)(EA/T − 1)(kA)².
    let k = PI / 4.0;
    let turns = |size: f64| {
        let l = string(200).stiffness(50.0 * TENSION);
        let mut l = l.shaped(|x| size * sin(k * x), |_| 0.0);
        // How much of the first shape there is. Stretching makes others too.
        let part = |l: &Line| (0..l.cells()).map(|i| l.y()[i] * sin(k * l.x(i))).sum::<f64>();
        // Time of the third crossing of zero.
        let (mut count, mut last) = (0, part(&l));
        loop {
            l.step();
            let now = part(&l);
            if (now < 0.0) != (last < 0.0) {
                count += 1;
                if count == 3 {
                    return 1.25 / (l.time() - l.step_size() * now / (now - last));
                }
            }
            last = now;
        }
    };
    let small = turns(1e-5);
    close(small, 0.5, 1e-3);
    for size in [0.02, 0.04] {
        let predicted = 9.0 / 64.0 * 49.0 * (k * size) * (k * size);
        close(turns(size) / small - 1.0, predicted, 0.05);
    }
    // A soft spring has EA = T, and then any size gives the same.
    let soft = |size: f64| {
        let mut l = string(200).stiffness(TENSION).shaped(|x| size * sin(k * x), |_| 0.0);
        go(&mut l, 3.3);
        l.y()[70] / size
    };
    close(soft(3.0), soft(1e-3), 1e-10);
}

#[test]
fn wav_3_drag_turns_wave_energy_into_heat() {
    let l = moving(string(400).ends(End::Fixed, End::Free).drag(0.05), 1.0, 0.2, 4.0);
    let found = follow(&mut l.clone(), 3.0);
    is(&found, "WAV-3", State::FailsAsPredicted);
    is(&found, "ENE-1", State::Holds);
    is(&found, "WAV-2", State::Holds);
}

#[test]
fn wav_3_counts_the_work_of_the_hand_and_of_a_source() {
    let shake = End::Moved(Shake { amplitude: 0.05, frequency: 2.0, begin: 0.0 });
    let found = follow(&mut string(400).ends(shake, End::Open), 5.0);
    is(&found, "WAV-3", State::Holds);
    // Section 16.4: in the steady part the power is ½μω²A²v.
    let mut l = string(400).ends(shake, End::Open);
    go(&mut l, 3.0);
    let before = l.tally.out.get();
    go(&mut l, 2.0);
    let power = (l.tally.out.get() - before) / 2.0;
    let w = TAU * 2.0;
    close(power, 0.5 * WEIGHT * w * w * 0.05 * 0.05 * 4.0, 5e-3);
    let mut buzzing = string(400).ends(End::Open, End::Fixed);
    buzzing.buzzer = Some(Buzzer { start: 1.0, velocity: 1.0, force: 0.1, frequency: 4.0, reach: 0.1 });
    is(&follow(&mut buzzing, 2.0), "WAV-3", State::Holds);
}

#[test]
fn wav_3_energy_error_converges() {
    let error = |n: u64| {
        let mut l = moving(string(n as usize), 1.0, 0.2, 4.0);
        let sum = |l: &Line| l.energy().0 + l.energy().1;
        let start = sum(&l);
        // In the middle of a reflection, where kinetic and stored differ most.
        go(&mut l, 0.75);
        sum(&l) / start - 1.0
    };
    converges(2, 1e-3, 200, error);
}

#[test]
fn wav_4_a_fixed_end_inverts_and_a_free_end_does_not() {
    for (end, sign) in [(End::Fixed, -1.0), (End::Free, 1.0)] {
        let mut l = moving(string(800).ends(End::Open, end), 2.5, 0.2, 4.0);
        go(&mut l, 0.75);
        // It has gone 1.5 m to the end and 1.5 m back.
        close(l.y_at(2.5), sign * 0.1, 2e-3);
        close(crest(&l), 2.5, 1e-3);
    }
    let mut l = moving(string(800).ends(End::Open, End::Open), 2.5, 0.2, 4.0);
    go(&mut l, 0.75);
    assert!(l.y().iter().all(|y| y.abs() < 1e-5), "nothing comes back from an open end");
}

fn joined(ratio: f64) -> Line {
    let l = Line::new(4.0, 800, 0.5, |x| if x < 2.0 { WEIGHT } else { ratio * WEIGHT }, |_| TENSION);
    moving(l.ends(End::Open, End::Open), 1.0, 0.15, 4.0)
}

#[test]
fn wav_4_part_goes_on_where_two_strings_join() {
    for ratio in [0.25f64, 4.0, 9.0] {
        let mut l = joined(ratio);
        let found = follow(&mut l, 0.45);
        for id in ["WAV-4", "WAV-3", "WAV-2"] {
            is(&found, id, State::Holds);
        }
        // Amplitudes: back is inverted only from the heavier string.
        let r = (1.0 - ratio.sqrt()) / (1.0 + ratio.sqrt());
        let back = 2.0 - (4.0 * l.time() - 1.0);
        close(l.y_at(back), 0.1 * r, 1e-2);
        let on = 2.0 + (4.0 * l.time() - 1.0) / ratio.sqrt();
        close(l.y_at(on), 0.1 * (1.0 + r), 1e-2);
    }
}

#[test]
fn wav_5_the_ends_choose_the_frequencies() {
    let cases = [
        (End::Fixed, End::Fixed, [1.0, 2.0, 3.0]),
        (End::Free, End::Free, [1.0, 2.0, 3.0]),
        // One closed end: odd numbers over 4L.
        (End::Fixed, End::Free, [0.5, 1.5, 2.5]),
    ];
    for (a, b, numbers) in cases {
        for n in numbers {
            let k = n * PI / 4.0;
            let shape = |x: f64| 0.1 * if a == End::Fixed { sin(k * x) } else { cos(k * x) };
            let mut l = string(400).ends(a, b).shaped(shape, |_| 0.0);
            is(&follow(&mut l, 10.0), "WAV-5", State::Holds);
            // After one period it is back.
            let mut l = string(400).ends(a, b).shaped(shape, |_| 0.0);
            go(&mut l, 1.0 / (n * 4.0 / 8.0));
            close(l.y_at(0.9), shape(0.9), 2e-3);
        }
    }
}

#[test]
fn wav_5_a_shaken_string_answers_most_near_those_frequencies() {
    let height = |f: f64| {
        let hand = End::Moved(Shake { amplitude: 0.01, frequency: f, begin: 0.0 });
        let mut l = string(200).ends(hand, End::Fixed).drag(0.02);
        go(&mut l, 60.0);
        let mut top = 0.0f64;
        for _ in 0..(1.0 / f / l.step_size()) as usize {
            l.step();
            top = l.y().iter().fold(top, |m, y| m.max(y.abs()));
        }
        top
    };
    for n in [1.0, 2.0, 3.0] {
        let on = height(0.5 * n);
        assert!(on > 5.0 * height(0.5 * n + 0.25), "f{n}");
        assert!(on > height(0.5 * n - 0.03) && on > height(0.5 * n + 0.03), "f{n}");
    }
}

#[test]
fn wave_laws_notice_bugs() {
    let after = |bug: Sabotage, seconds: f64| {
        let mut l = moving(string(400).ends(End::Fixed, End::Open), 1.0, 0.2, 4.0);
        l.sabotage = Some(bug);
        follow(&mut l, seconds)
    };
    is(&after(Sabotage::WrongPull, 0.4), "WAV-1", State::Broken);
    is(&after(Sabotage::OneSided, 0.4), "WAV-3", State::Broken);
    is(&after(Sabotage::LostHeat, 1.5), "WAV-3", State::Broken);
    is(&after(Sabotage::Uneven, 0.4), "WAV-2", State::Broken);
    let mut l = moving(string(400), 1.0, 0.2, 4.0);
    l.sabotage = Some(Sabotage::WrongPull);
    is(&follow(&mut l, 3.0), "WAV-5", State::Broken);
    let mut l = joined(4.0);
    l.sabotage = Some(Sabotage::WeakHalf);
    is(&follow(&mut l, 0.45), "WAV-4", State::Broken);
}

#[test]
fn wave_laws_on_random_strings() {
    let mut r = Random::new(16);
    let ends = [End::Fixed, End::Free, End::Open];
    for _ in 0..25 {
        let (a, b) = (ends[r.bits() as usize % 3], ends[r.bits() as usize % 3]);
        let ratio = r.range(0.3, 3.0);
        let split = if r.bits().is_multiple_of(2) { r.range(1.0, 3.0) } else { 9.0 };
        let mu = |x: f64| if x < split { WEIGHT } else { ratio * WEIGHT };
        let drag = if r.bits().is_multiple_of(3) { 0.03 } else { 0.0 };
        let (at, wide, push) = (r.range(0.8, 1.6), r.range(0.15, 0.3), r.range(-0.5, 0.5));
        let mut l = Line::new(4.0, 300, 0.4, mu, |_| TENSION)
            .ends(a, b)
            .drag(drag)
            .shaped(|x| 0.1 * bump(x, at, wide), |x| push * bump(x, at, wide));
        let seconds = r.range(0.3, 6.0);
        for v in follow(&mut l, seconds) {
            assert_ne!(v.state(), State::Broken, "{v:?}");
        }
    }
}

// ---- Doppler --------------------------------------------------------------------

/// Frequency heard in a pipe without ends, for a source and a listener that move
/// relative to the air.
fn heard(v_s: f64, v_o: f64, cells: usize) -> f64 {
    // 60 m of air of speed 1 m/s and unit weight; the listener is ahead.
    let mut l = Line::new(60.0, cells, 0.5, |_| 1.0, |_| 1.0).ends(End::Open, End::Open);
    l.buzzer = Some(Buzzer { start: 20.0, velocity: v_s, force: 1.0, frequency: 1.0, reach: 0.2 });
    l.listen(40.0, -v_o);
    go(&mut l, 38.0);
    l.ears[0].frequency().unwrap()
}

#[test]
fn wav_6_source_and_listener_count_differently_in_a_medium() {
    for (v_s, v_o) in [(0.0, 0.0), (0.4, 0.0), (0.0, 0.4), (0.3, 0.2), (-0.3, 0.1), (-0.5, -0.2)] {
        close(heard(v_s, v_o, 3000), (1.0 + v_o) / (1.0 - v_s), 2e-3);
    }
    let error = |n: u64| heard(0.4, 0.0, n as usize) - 1.0 / 0.6;
    converges(2, 5e-3, 1200, error);
    // Closing in at the same 0.4 either way does not sound the same.
    assert!(heard(0.4, 0.0, 1500) - heard(0.0, 0.4, 1500) > 0.1);
}

fn siren(velocity: V3) -> Sheet {
    let mut room = Room::empty([12.0, 7.5]);
    room.speakers.push(Speaker {
        start: v3(-3.0, 0.0, 0.0),
        velocity,
        frequency: 500.0,
        begin: 0.0,
        flow: 1e-3,
        radius: 0.2,
    });
    let mut s = Sheet::new(room, 240);
    s.listen(v3(4.0, 0.3, 0.0), V3::ZERO);
    s.listen(v3(-4.4, 0.0, 0.0), V3::ZERO);
    s.listen(v3(3.0, 2.0, 0.0), v3(-60.0, 0.0, 0.0));
    s
}

#[test]
fn wav_6_and_7_in_a_room() {
    let mut s = siren(v3(100.0, 0.0, 0.0));
    let books = RoomBooks::open(&s, false);
    while s.time() < 0.04 {
        s.step();
    }
    let found = books.check(&s, 1e-3);
    is(&found, "WAV-6", State::Holds);
    is(&found, "WAV-7", State::FailsAsPredicted);
    is(&found, "WAV-3", State::Holds);
    let tone = |i: usize| s.ears[i].frequency().unwrap();
    assert!(tone(0) > 680.0 && tone(1) < 400.0, "{} {}", tone(0), tone(1));
    // The bug: a source that stands still.
    let mut s = siren(v3(100.0, 0.0, 0.0));
    s.sabotage = Some(Sabotage::StuckSource);
    while s.time() < 0.04 {
        s.step();
    }
    is(&books.check(&s, 1e-3), "WAV-6", State::Broken);
}

#[test]
fn wav_6_beyond_the_speed_of_sound_there_is_a_cone_and_silence_ahead() {
    let v = Air::USUAL.speed();
    let mut s = siren(V3::X * 1.6 * v);
    s.change(|r| r.speakers[0].start = v3(-4.5, 0.0, 0.0));
    let books = RoomBooks::open(&s, false);
    while s.time() < 0.0085 {
        s.step();
    }
    is(&books.check(&s, 1e-3), "WAV-6", State::FailsAsPredicted);
    // Sine of the angle of the cone is v/v_S. Above the middle of the path, the
    // sound has got as far as the cone and no further.
    let (at, slope) = (s.room().speakers[0].at(s.time()).x, 1.0 / (1.6f64 * 1.6 - 1.0).sqrt());
    let x = at - 2.5;
    let loud = |y: f64| {
        // Largest pressure within half a wave along the way in.
        (0..14).map(|i| s.pressure_at(v3(x, y - 0.05 * f64::from(i), 0.0)).abs()).fold(0.0, f64::max)
    };
    let (edge, most) = (2.5 * slope, loud(2.5 * slope));
    assert!(loud(edge + 1.1) < 0.03 * most, "silent outside: {} {most}", loud(edge + 1.1));
}

/// Two bodies, their clocks and light between them, in any frame.
#[test]
fn wav_7_light_depends_only_on_relative_speed() {
    let c = 1.0;
    let m = Spacetime::Minkowski { c };
    let ratio = |source: f64, eye: f64| {
        // Ticks of the source, one second apart on its own clock. It is ahead,
        // and light goes back to the eye.
        let g = |u: f64| 1.0 / m.clock_rate(m.momentum(V3::X * u, 1.0), 1.0);
        let arrive = |n: f64| {
            let sent = n * g(source);
            let x = 5.0 + source * sent;
            // x − c(t − sent) = eye t
            let t = (x + c * sent) / (c + eye);
            t / g(eye)
        };
        1.0 / (arrive(8.0) - arrive(7.0))
    };
    for (source, eye) in [(0.0, 0.5), (-0.5, 0.0), (-0.3, 0.6), (0.7, 0.1), (0.4, 0.4)] {
        let u = m.relative_velocity(V3::X * eye, V3::X * source).x;
        close(ratio(source, eye), ((1.0 + u) / (1.0 - u)).sqrt(), 1e-13);
    }
    // Out of scope: a source that passes sideways neither nears nor leaves, but
    // its clock is slow, so the light is seen 1/γ as often.
    let u = v3(0.0, 0.6, 0.0);
    let arrive = |n: f64| {
        let sent = n / m.clock_rate(m.momentum(u, 1.0), 1.0);
        let at = v3(1e6, 0.0, 0.0) + u * sent;
        sent + at.length() / c - 1e6
    };
    close(1.0 / (arrive(0.5) - arrive(-0.5)), 0.8, 1e-6);
    // For sound the same two cases differ.
    assert!((heard(0.5, 0.0, 1500) - heard(0.0, 0.5, 1500)).abs() > 0.1);
}

// ---- sound in a room --------------------------------------------------------------

fn speaker(at: V3) -> Speaker {
    Speaker { start: at, velocity: V3::ZERO, frequency: 500.0, begin: 0.0, flow: 1e-3, radius: 0.2 }
}

fn busy() -> Room {
    let mut room = Room::empty([6.0, 4.0]);
    room.speakers = vec![speaker(v3(-1.5, 0.5, 0.0)), speaker(v3(-1.5, -0.6, 0.0))];
    room.walls.push(Wall { a: v3(0.5, -1.6, 0.0), b: v3(0.5, -0.2, 0.0), thick: 0.15 });
    room.pockets.push(Pocket { at: v3(0.6, 0.9, 0.0), radius: 0.5, warmth: 0.6 });
    room
}

fn sound(room: Room, cells: usize, seconds: f64) -> (Sheet, Vec<Verdict>) {
    let mut s = Sheet::new(room, cells);
    let mut books = RoomBooks::open(&s, true);
    while s.time() < seconds {
        s.step();
        books.enter();
    }
    let found = books.check(&s, 1e-3);
    (s, found)
}

#[test]
fn wave_laws_hold_in_a_room_with_walls_and_cold_air() {
    for closed in [false, true] {
        let (_, found) = sound(Room { closed, ..busy() }, 120, 0.03);
        for id in ["WAV-2", "WAV-3", "ENE-1"] {
            is(&found, id, State::Holds);
        }
    }
}

#[test]
fn wave_laws_notice_bugs_in_a_room() {
    for (bug, id) in [(Sabotage::LostHeat, "WAV-3"), (Sabotage::Uneven, "WAV-2")] {
        let mut s = Sheet::new(busy(), 120);
        s.sabotage = Some(bug);
        let mut books = RoomBooks::open(&s, true);
        while s.time() < 0.03 {
            s.step();
            books.enter();
        }
        is(&books.check(&s, 1e-3), id, State::Broken);
    }
}

/// Sound from the middle reaches every side after the same time.
#[test]
fn wav_1_in_a_room_the_speed_is_the_same_in_every_direction() {
    let v = Air::USUAL.speed();
    let reached = |to: V3, cells: usize| {
        let room = Room { closed: true, ..Room::empty([6.0, 6.0]) };
        let mut s = Sheet::new(room, cells).pressed(|r| exp(-r.length_squared() / 0.08));
        // Two places in one direction, so that how it started does not count.
        let (near, far) = (to * 1.0, to * 2.0);
        let (mut a, mut b) = ((0.0, 0.0), (0.0, 0.0));
        while s.time() < 2.8 / v {
            s.step();
            for (r, best) in [(near, &mut a), (far, &mut b)] {
                let p = s.pressure_at(r);
                if p > best.1 {
                    *best = (s.time(), p);
                }
            }
        }
        1.0 / (b.0 - a.0)
    };
    let slant = 1.0 / 2.0f64.sqrt();
    let (along, across) = (reached(V3::X, 180), reached(v3(slant, slant, 0.0), 180));
    close(along, across, 2e-2);
    close(along, v, 2e-2);
}

/// Section 17.1: where the paths differ by half a wave the two speakers cancel.
#[test]
fn wav_2_two_speakers_are_silent_where_paths_differ_by_half_a_wave() {
    let v = Air::USUAL.speed();
    let wave = v / 500.0;
    let mut room = Room::empty([12.0, 7.5]);
    let (a, b) = (v3(-2.0, 1.0, 0.0), v3(-2.0, -1.0, 0.0));
    room.speakers = vec![speaker(a), speaker(b)];
    // Along the line x = 2.5, find where the paths differ by a half and a whole.
    let differ = |y: f64| (v3(2.5, y, 0.0) - b).length() - (v3(2.5, y, 0.0) - a).length();
    let find = |want: f64| {
        let (mut low, mut high) = (0.0, 3.0);
        for _ in 0..50 {
            let middle = (low + high) / 2.0;
            if differ(middle) < want { low = middle } else { high = middle }
        }
        low
    };
    let mut s = Sheet::new(room, 240);
    for want in [0.0, wave / 2.0, wave] {
        s.listen(v3(2.5, find(want), 0.0), V3::ZERO);
    }
    let mut late = [0.0f64; 3];
    while s.time() < 0.03 {
        s.step();
        if s.time() > 0.026 {
            for (m, e) in late.iter_mut().zip(&s.ears) {
                *m = m.max(e.now().abs());
            }
        }
    }
    assert!(late[1] < 0.12 * late[0], "{late:?}");
    close(late[2], late[0], 0.12);
}

/// Without outer walls about half a percent of the energy comes back.
#[test]
fn wav_3_sound_leaves_an_open_room() {
    let room = Room::empty([12.0, 7.5]);
    // Rings about as wide as the waves of a speaker.
    let ring = |r: V3| cos(9.0 * r.length()) * exp(-r.length_squared() / 0.3);
    let mut s = Sheet::new(room, 240).pressed(ring);
    let start = s.energy().0 + s.energy().1;
    let books = RoomBooks::open(&s, false);
    while s.time() < 0.03 {
        s.step();
    }
    is(&books.check(&s, 1e-3), "WAV-3", State::Holds);
    let left = (s.energy().0 + s.energy().1) / start;
    assert!(left < 6e-3, "{left:e} of the energy came back");
}
