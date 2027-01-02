//! A field for a number with its unit. Drag it sideways, or tap it and type: a plain
//! number is in the unit that is shown, and any other unit that fits works too, such
//! as `90 km/h` or `2 Earths`.

use crate::lab::Edit;
use crate::{format, theme};
use eframe::egui::{self, Id, RichText, Ui};
use fs_core::constants::{EARTH_MASS, EARTH_RADIUS, NATURE, SUN_MASS};
use fs_core::math::TAU;
use fs_expr::Unit;
use std::cell::Cell;

/// From what size on a unit is used, how large it is, and its name. The first is used
/// for what is smaller too.
type Scale = (f64, f64, &'static str);

/// A kind of quantity: the units in which it is shown, those that can only be typed,
/// and the one that everything is kept in, as formulas write it.
#[derive(Debug)]
pub struct Family {
    shown: &'static [Scale],
    typed: &'static [(&'static str, f64)],
    base: &'static str,
    /// What stands there instead of a 0, if that has a name.
    nothing: &'static str,
}

pub const LENGTH: Family = Family {
    shown: &[
        (0.0, 1e-3, "mm"),
        (1e-2, 1e-2, "cm"),
        (1.0, 1.0, "m"),
        (1e4, 1e3, "km"),
        (1e9, 1e9, "million km"),
        (1e16, 9.460_730_472_580_8e15, "ly"),
    ],
    typed: &[("Earth", EARTH_RADIUS), ("Earths", EARTH_RADIUS), ("Sun", 6.957e8), ("Suns", 6.957e8)],
    base: "m",
    nothing: "",
};
pub const MASS: Family = Family {
    shown: &[(0.0, 1e-3, "g"), (1.0, 1.0, "kg")],
    typed: &[
        ("Earth", EARTH_MASS),
        ("Earths", EARTH_MASS),
        ("Sun", SUN_MASS),
        ("Suns", SUN_MASS),
        ("t", 1e3),
    ],
    base: "kg",
    nothing: "",
};
pub const SPEED: Family = Family {
    shown: &[(0.0, 1e-3, "mm/s"), (1e-2, 1.0, "m/s"), (1e4, 1e3, "km/s")],
    typed: &[("c", NATURE.c)],
    base: "m/s",
    nothing: "",
};
pub const TIME: Family = Family {
    shown: &[
        (0.0, 1e-9, "ns"),
        (1e-6, 1e-6, "µs"),
        (1e-3, 1e-3, "ms"),
        (1.0, 1.0, "s"),
        (7200.0, 3600.0, "h"),
        (172_800.0, 86_400.0, "days"),
        (3.155_76e7, 3.155_76e7, "years"),
    ],
    typed: &[("day", 86_400.0), ("year", 3.155_76e7)],
    base: "s",
    nothing: "",
};
/// Of one turn.
pub const TURN: Family = Family { nothing: "does not turn", ..TIME };
pub const CHARGE: Family = Family {
    shown: &[(0.0, 1e-9, "nC"), (1e-7, 1e-6, "µC"), (1e-3, 1e-3, "mC"), (1.0, 1.0, "C")],
    typed: &[],
    base: "C",
    nothing: "",
};
pub const PRESSURE: Family = Family {
    shown: &[(0.0, 1e3, "kPa"), (1e6, 1e6, "MPa"), (1e9, 1e9, "GPa")],
    typed: &[],
    base: "Pa",
    nothing: "",
};
pub const FORCE: Family = Family {
    shown: &[(0.0, 1.0, "N"), (1e4, 1e3, "kN"), (1e6, 1e6, "MN")],
    typed: &[],
    base: "N",
    nothing: "",
};
pub const DENSITY: Family =
    Family { shown: &[(0.0, 1.0, "kg/m³")], typed: &[], base: "kg/m^3", nothing: "" };
pub const PULL: Family =
    Family { shown: &[(0.0, 1.0, "m/s²")], typed: &[("g", 9.8)], base: "m/s^2", nothing: "" };
pub const STIFFNESS: Family = Family { shown: &[(0.0, 1.0, "N/m")], typed: &[], base: "N/m", nothing: "" };
pub const ANGLE: Family =
    Family { shown: &[(0.0, 1.0, "°")], typed: &[("rad", 360.0 / TAU)], base: "", nothing: "" };
pub const PLAIN: Family = Family { shown: &[(0.0, 1.0, "")], typed: &[("%", 0.01)], base: "", nothing: "" };

impl Family {
    fn scale(&self, v: f64) -> &'static Scale {
        if v == 0.0 {
            // What a person would type into an empty field.
            return self.shown.iter().find(|s| s.1 == 1.0).unwrap_or(&self.shown[0]);
        }
        self.shown.iter().rev().find(|s| v.abs() >= s.0).unwrap_or(&self.shown[0])
    }

    pub fn show(&self, v: f64) -> String {
        if v == 0.0 && !self.nothing.is_empty() {
            return self.nothing.into();
        }
        let (_, size, name) = self.scale(v);
        match *name {
            "" => format::number(v / size),
            "°" => format!("{}°", format::number(v)),
            name => format!("{} {name}", format::number(v / size)),
        }
    }

    /// What a person typed. `was` is the value that the field had, for the unit.
    pub fn read(&self, text: &str, was: f64) -> Option<f64> {
        let (x, unit) = split(text)?;
        if unit.is_empty() {
            return Some(x * self.scale(was).1);
        }
        let named = self.shown.iter().map(|s| (s.2, s.1)).chain(self.typed.iter().copied());
        if let Some((_, size)) = named.into_iter().find(|n| n.0.replace(' ', "") == unit) {
            return Some(x * size);
        }
        let unit = Unit::parse(&unit.replace('²', "^2").replace('³', "^3")).ok()?;
        let base = if self.base.is_empty() { Unit::ONE } else { Unit::parse(self.base).ok()? };
        (unit.dim == base.dim && !self.base.is_empty()).then(|| unit.to_si(x))
    }
}

/// The number at the start, and what follows it, without gaps.
fn split(text: &str) -> Option<(f64, String)> {
    let text: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let text = text.replace('−', "-").replace(',', "");
    let all: Vec<char> = text.chars().collect();
    let mut at = usize::from(matches!(all.first(), Some('-' | '+')));
    while all.get(at).is_some_and(|c| c.is_ascii_digit() || *c == '.') {
        at += 1;
    }
    let mut number: String = all[..at].iter().collect();
    let raised = |c: char| "⁰¹²³⁴⁵⁶⁷⁸⁹".chars().position(|r| r == c).map(|d| d.to_string());
    if all[at..].starts_with(&['×', '1', '0']) {
        // As it is shown: 5.97 × 10²⁴.
        at += 3;
        number.push('e');
        if all.get(at) == Some(&'⁻') {
            number.push('-');
            at += 1;
        }
        while let Some(d) = all.get(at).and_then(|&c| raised(c)) {
            number += &d;
            at += 1;
        }
    } else if matches!(all.get(at), Some('e' | 'E')) {
        let sign = usize::from(matches!(all.get(at + 1), Some('-' | '+')));
        let digits = all[at + 1 + sign..].iter().take_while(|c| c.is_ascii_digit()).count();
        if digits > 0 {
            let end = at + 1 + sign + digits;
            number.extend(&all[at..end]);
            at = end;
        }
    }
    let x: f64 = number.parse().ok()?;
    x.is_finite().then(|| (x, all[at..].iter().collect()))
}

/// What a field is for.
pub struct Number<'a> {
    pub name: &'a str,
    /// Said when it is pointed at.
    pub hint: &'a str,
    pub family: &'static Family,
    pub limits: [f64; 2],
    /// How much a point of dragging changes it.
    pub pace: f64,
    /// The hint stands below it too, for what not everyone knows.
    pub told: bool,
}

/// A gesture is one edit, however many frames it takes.
pub fn edit_of(ui: &Ui, id: Id, changed: bool, held: bool) -> Edit {
    let key = id.with("begun");
    let begun = ui.data(|d| d.get_temp::<bool>(key)).unwrap_or(false);
    if changed {
        ui.data_mut(|d| d.insert_temp(key, held));
        return if begun { Edit::More } else { Edit::New };
    }
    if begun && !held {
        ui.data_mut(|d| d.remove::<bool>(key));
    }
    Edit::None
}

impl Number<'_> {
    /// The new value if it was changed, and which kind of edit that is.
    pub fn field(&self, ui: &mut Ui, value: f64) -> Option<(f64, Edit)> {
        let id = ui.next_auto_id();
        let (kept, said) = (id.with("kept"), id.with("said"));
        // While a person types, the thing may move on. What they see must not.
        let typing = ui.memory(|m| m.has_focus(id));
        let before = ui.data(|d| d.get_temp::<f64>(kept));
        let was = if typing || before.is_some() { before.unwrap_or(value) } else { value };
        if typing {
            ui.data_mut(|d| d.insert_temp(kept, was));
        } else if before.is_some() {
            ui.data_mut(|d| d.remove::<f64>(kept));
        }
        let family = self.family;
        let shown = family.show(was);
        let (mut new, note) = (was, Cell::new(None));
        let read = |text: &str| {
            // Looking at a rounded number and leaving it again must not round it.
            if text.trim() == shown {
                return Some(was);
            }
            let x = family.read(text, was);
            note.set(Some(match x {
                None => format!("Type a number, with a unit if you like, such as {}.", family.show(was)),
                Some(x) if x < self.limits[0] => format!("At least {}.", family.show(self.limits[0])),
                Some(x) if x > self.limits[1] => format!("At most {}.", family.show(self.limits[1])),
                Some(_) => String::new(),
            }));
            x
        };
        let field = egui::DragValue::new(&mut new)
            .speed(self.pace)
            .range(self.limits[0]..=self.limits[1])
            .clamp_existing_to_range(false)
            .update_while_editing(false)
            .custom_formatter(|v, _| family.show(v))
            .custom_parser(read);
        let r = ui.add(field).on_hover_text(self.hint);
        let changed = r.changed() && new != was;
        if r.changed() {
            ui.data_mut(|d| d.remove::<f64>(kept));
        }
        if let Some(text) = note.take() {
            ui.data_mut(|d| d.insert_temp(said, text));
        } else if r.dragged() || r.gained_focus() {
            ui.data_mut(|d| d.remove::<String>(said));
        }
        let edit = edit_of(ui, id, changed, r.dragged());
        changed.then_some((new, edit))
    }

    /// The same with its name before it, and under it what went wrong with the last
    /// number that was typed.
    pub fn row(&self, ui: &mut Ui, value: f64) -> Option<(f64, Edit)> {
        let mut out = None;
        ui.push_id(self.name, |ui| {
            let mut said = None;
            let field = |ui: &mut Ui| {
                let id = ui.next_auto_id().with("said");
                out = self.field(ui, value);
                said = ui.data(|d| d.get_temp::<String>(id)).filter(|t| !t.is_empty());
            };
            crate::panels::row(ui, field, RichText::new(self.name));
            if self.told {
                ui.add(egui::Label::new(RichText::new(self.hint).small().color(theme::SOFT_INK)).wrap());
            }
            if let Some(text) = said {
                let text = RichText::new(text).small().color(theme::ink(theme::ACCELERATION));
                ui.add(egui::Label::new(text).wrap());
            }
        });
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_typed_is_understood() {
        let all = [
            (&LENGTH, "3", 0.05, 0.03),
            (&LENGTH, "3", 20.0, 3.0),
            (&LENGTH, "3 km", 0.05, 3000.0),
            (&LENGTH, "149.6 million km", 1.0, 1.496e11),
            (&LENGTH, "1 au", 1.0, 149_597_870_700.0),
            (&LENGTH, "2 Earths", 1.0, 2.0 * EARTH_RADIUS),
            (&MASS, "5.97 × 10²⁴ kg", 1.0, 5.97e24),
            (&MASS, "2e30", 1.0, 2e30),
            (&MASS, "1.4Suns", 1.0, 1.4 * SUN_MASS),
            (&MASS, "58 g", 1.0, 0.058),
            (&SPEED, "90 km/h", 1.0, 25.0),
            (&SPEED, "−0.1 c", 1.0, -0.1 * NATURE.c),
            (&CHARGE, "-2", 1e-6, -2e-6),
            (&PRESSURE, "2e6 Pa", 1e9, 2e6),
            (&DENSITY, "1 g/cm^3", 1.0, 1000.0),
            (&PULL, "1.62", 9.8, 1.62),
            (&PULL, "1.62 m/s²", 9.8, 1.62),
            (&TIME, "24 h", 1.0, 86_400.0),
            (&ANGLE, "30°", 1.0, 30.0),
            (&FORCE, "2 kN", 1.0, 2000.0),
            (&PLAIN, "80 %", 1.0, 0.8),
        ];
        for (family, text, was, v) in all {
            let found = family.read(text, was).unwrap_or_else(|| panic!("{text}"));
            assert!((found / v - 1.0).abs() < 1e-12, "{text}: {found}");
        }
        for (family, text) in
            [(&LENGTH, "3 kg"), (&MASS, "heavy"), (&MASS, ""), (&PLAIN, "3 m"), (&ANGLE, "4 kg")]
        {
            assert_eq!(family.read(text, 1.0), None, "{text}");
        }
    }

    #[test]
    fn what_is_shown_can_be_typed_back() {
        for family in
            [&LENGTH, &MASS, &SPEED, &TIME, &CHARGE, &PRESSURE, &DENSITY, &PULL, &STIFFNESS, &ANGLE, &PLAIN]
        {
            for v in [1e-9, 0.04, 0.5, 1.0, 12.5, 7777.0, 3e6, 4.5e9, 6e24, -0.3, -2e11, 0.0] {
                let back = family.read(&family.show(v), 1.0).unwrap();
                assert!((back - v).abs() <= 6e-3 * v.abs(), "{family:?}: {v} as {}", family.show(v));
            }
        }
    }
}
