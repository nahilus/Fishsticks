//! OPT-6, OPT-7, OPT-10 and OPT-13 to OPT-17 on the optical table, where only
//! Maxwell's equations are at work.

use fs_core::math::PI;
use fs_laws::{State, Verdict, check_table};
use fs_optics::table::{Piece, Shine, What};
use fs_optics::{AIR, Film, GLASSES, Kind, Slits, Table};

const UM: f64 = 1e-6;
const WHOLE: f64 = 30.0 * UM;

fn beam(shine: Shine, wide: f64, half: f64, x: f64, y: f64) -> Piece {
    Piece::new(What::Beam { shine, wide, half }, x, y)
}

fn wall(count: usize, width: f64, apart: f64, x: f64, y: f64) -> Piece {
    let slits = Slits { count, width: width * UM, apart: apart * UM };
    Piece::new(What::Wall { slits, half: WHOLE }, x, y)
}

fn settle(mut table: Table) -> Table {
    while !table.settled() {
        table.step();
    }
    table
}

#[track_caller]
fn is(table: &Table, id: &str, state: State) -> Verdict {
    let all = check_table(table);
    let v = all.iter().find(|v| v.law.id == id).unwrap_or_else(|| panic!("{id} was not checked: {all:?}"));
    println!("{id}: {:?} against {:?} ± {}", v.measured, v.expected, v.tolerance);
    assert_eq!(v.state(), state, "{id}: {v:?}");
    v.clone()
}

fn books(table: &Table) {
    is(table, "MAG-2", State::Holds);
    is(table, "MAG-6", State::Holds);
}

/// Michelson's instrument with arms of these lengths, in micrometres.
fn arms(shine: Shine, across: f64, up: f64) -> Table {
    let (x, y) = (5.5, 5.0);
    Table::new(
        [300, 290],
        vec![
            beam(shine, 0.0, 3.0 * UM, 2.3, y),
            Piece::new(What::Coat { half: 3.4 * UM }, x, y).turned(-PI / 4.0),
            Piece::new(What::Mirror { half: 2.6 * UM }, x + across, y),
            Piece::new(What::Mirror { half: 2.6 * UM }, x, y + up).turned(PI / 2.0),
            Piece::new(What::Meter { half: 0.8 * UM }, x, 2.0).turned(PI / 2.0),
        ],
    )
}

#[test]
fn opt_13_two_arms_measure_parts_of_a_wave() {
    std::thread::scope(|s| {
        for (wave, across) in [(0.6, 6.0), (0.6, 6.05), (0.6, 6.1), (0.6, 6.15), (0.45, 6.1), (0.7, 5.0)] {
            s.spawn(move || {
                let table = settle(arms(Shine::One(wave * UM), across, 6.0));
                is(&table, "OPT-13", State::Holds);
                books(&table);
            });
        }
        s.spawn(|| {
            let wrong = settle(arms(Shine::One(0.6 * UM), 7.2, 6.0).sabotage());
            is(&wrong, "OPT-13", State::Broken);
        });
    });
}

/// Light that is missing at the meter has gone back to the lamp.
#[test]
fn light_that_cancels_at_the_meter_goes_the_other_way() {
    let both = |across: f64| {
        let table = settle(arms(Shine::One(0.6 * UM), across, 6.0));
        let back = Piece::new(What::Meter { half: 0.6 * UM }, 1.8, 5.0);
        (table.meter(&table.things()[4])[0], table.meter(&back)[0])
    };
    let (bright, dark) = (both(6.0), both(6.15));
    assert!(bright.0 > 10.0 * dark.0 && dark.1 > 10.0 * bright.1, "{bright:?} {dark:?}");
}

#[test]
fn opt_16_more_slits_tell_colours_apart() {
    std::thread::scope(|s| {
        for (count, shine) in [(4, Shine::One(0.6 * UM)), (7, Shine::Gas(4)), (10, Shine::Gas(0))] {
            s.spawn(move || {
                let things = vec![beam(shine, 0.0, WHOLE, 2.0, 7.0), wall(count, 0.5, 1.05, 3.0, 7.0)];
                let table = settle(Table::new([180, 280], things.clone()));
                is(&table, "OPT-16", State::Holds);
                is(&table, "OPT-6", State::Holds);
                books(&table);
                let wrong = settle(Table::new([180, 280], things).sabotage());
                is(&wrong, if count > 4 { "OPT-16" } else { "OPT-6" }, State::Broken);
            });
        }
    });
}

#[test]
fn opt_17_stripes_fade_in_light_from_a_wide_lamp() {
    std::thread::scope(|s| {
        for wide in [0.05, 0.12, 0.2, 0.3] {
            s.spawn(move || {
                let lamp = beam(Shine::One(0.6 * UM), wide, WHOLE, 1.9, 6.0);
                let table = settle(Table::new([240, 240], vec![lamp, wall(2, 0.8, 2.4, 4.0, 6.0)]));
                is(&table, "OPT-17", State::Holds);
            });
        }
        s.spawn(|| {
            let lamp = beam(Shine::One(0.6 * UM), 0.15, WHOLE, 1.9, 6.0);
            let table = Table::new([240, 240], vec![lamp, wall(2, 0.8, 3.2, 4.0, 6.0)]);
            is(&settle(table.sabotage()), "OPT-17", State::Broken);
        });
    });
}

fn sky(radius: f64, count: usize, seed: u64) -> Table {
    let half = [2.6 * UM, 1.2 * UM];
    let dust = What::Dust { half, count, radius: radius * UM, seed };
    Table::new([260, 220], vec![beam(Shine::White, 0.0, 2.2 * UM, 2.0, 5.5), Piece::new(dust, 5.8, 5.5)])
}

#[test]
fn opt_14_small_bits_throw_blue_aside_and_large_ones_do_not() {
    std::thread::scope(|s| {
        for (radius, count, seed, state) in [
            (0.03, 40, 1, State::Holds),
            (0.03, 90, 2, State::Holds),
            (0.04, 40, 3, State::Holds),
            (0.04, 40, 4, State::Holds),
            (0.05, 20, 5, State::Holds),
            (0.12, 3, 5, State::FailsAsPredicted),
            (0.12, 3, 6, State::FailsAsPredicted),
            (0.16, 2, 7, State::FailsAsPredicted),
        ] {
            s.spawn(move || {
                let table = settle(sky(radius, count, seed));
                println!("{radius} {count}");
                is(&table, "OPT-14", state);
            });
        }
    });
}

#[test]
fn opt_15_grains_fade_with_every_part_out_of_step() {
    std::thread::scope(|s| {
        for (wide, deep, state) in [
            (0.0, 1.2, State::Holds),
            (0.0, 2.0, State::Holds),
            (0.45, 1.2, State::Holds),
            (0.45, 2.0, State::Holds),
            (0.1, 1.2, State::FailsAsPredicted),
        ] {
            s.spawn(move || {
                for seed in 0..4 {
                    let rough = What::Rough { half: WHOLE, deep: deep * UM, seed };
                    let lamp = beam(Shine::One(0.55 * UM), wide, WHOLE, 2.0, 6.0);
                    let table = settle(Table::new([240, 240], vec![lamp, Piece::new(rough, 4.0, 6.0)]));
                    is(&table, "OPT-15", state.clone());
                }
            });
        }
    });
}

/// A film on the grid throws back what the sum of all its reflections says.
#[test]
fn a_film_on_the_table_agrees_with_the_formula() {
    let wave = 0.6 * UM;
    let glass = GLASSES[1];
    let formula = Film { above: 1.0, film: glass.index(wave) / AIR, below: 1.0 };
    std::thread::scope(|s| {
        for thick in [0.1, 0.2, 0.35, 0.45] {
            s.spawn(move || {
                let film = Kind::Block { size: [thick * UM, 2.0 * WHOLE], glass };
                let film = Piece::new(What::Glass { kind: film, frame: 0.0 }, 6.0, 10.0);
                let lamp = beam(Shine::One(wave), 0.0, WHOLE, 3.0, 10.0);
                let table = settle(Table::new([200, 400], vec![lamp, film]));
                let found = table.meter(&Piece::new(What::Meter { half: 0.5 * UM }, 2.2, 10.0))[0];
                let says = formula.reflected(thick * UM, wave, 1.0);
                println!("{thick}: {found} {says}");
                assert!((found - says).abs() < 0.02, "{thick}: {found} {says}");
            });
        }
    });
}

#[test]
fn nothing_is_claimed_where_something_is_in_the_way() {
    let lamp = beam(Shine::One(0.6 * UM), 0.0, WHOLE, 1.9, 6.0);
    let ball = What::Glass { kind: Kind::Drop { radius: UM, glass: GLASSES[0] }, frame: 0.0 };
    let table = Table::new([240, 240], vec![lamp, wall(2, 0.8, 2.4, 4.0, 6.0), Piece::new(ball, 7.0, 6.0)]);
    let all = check_table(&settle(table));
    assert!(all.iter().all(|v| v.law.id.starts_with("MAG")), "{all:?}");
}
