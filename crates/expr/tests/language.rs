//! The language on its own: units, vectors and what is refused.

use fs_core::{Anchor, Id, Observer, System, V3, v3};
use fs_expr::{Data, Dim, Formula, Quantity, Source, Unit, Value};

/// One ball of 2 kg moving at (3, 4) m/s for Road, and at (1, 4) m/s for Truck.
struct Toy;

impl Source for Toy {
    fn find(&self, name: &str) -> Option<Id> {
        ["Road", "Truck", "Ball"].iter().position(|n| n.eq_ignore_ascii_case(name)).map(|i| Id(i as u32))
    }
    fn exists(&self, _: Id) -> bool {
        true
    }
    fn is_body(&self, id: Id) -> bool {
        id == Id(2)
    }
    fn names(&self) -> Vec<String> {
        vec!["Road".into(), "Truck".into(), "Ball".into()]
    }
    fn variable(&self, name: &str) -> Option<Value> {
        (name == "gap").then(|| Value::number(5.0, Dim([1, 0, 0, 0, 0, 0])))
    }
    fn variables(&self) -> Vec<String> {
        vec!["gap".into()]
    }
    fn constant(&self, name: &str) -> Option<Value> {
        (name == "pi").then(|| Value::number(std::f64::consts::PI, Dim::NONE))
    }
    fn selected(&self) -> Option<Id> {
        Some(Id(2))
    }
    fn system(&self) -> System {
        System::new([Id(2)])
    }
    fn everything(&self) -> System {
        self.system()
    }
    fn observer(&self) -> Observer {
        Id(0).into()
    }
    fn measure(&self, what: Quantity, _: &Anchor, by: &Observer) -> Result<Data, String> {
        let v = if by.anchor == Anchor::At(Id(1)) { v3(1.0, 4.0, 0.0) } else { v3(3.0, 4.0, 0.0) };
        Ok(match what {
            Quantity::Velocity => Data::Vector(v),
            Quantity::Mass => Data::Number(2.0),
            Quantity::Kinetic => Data::Number(v.length_squared()),
            _ => Data::Number(1.0),
        })
    }
    fn force(&self, _: Id, _: Option<Id>, _: &Observer) -> Result<V3, String> {
        Ok(V3::ZERO)
    }
}

fn value(text: &str) -> Value {
    Formula::parse(text).and_then(|f| f.eval(&Toy)).unwrap_or_else(|e| panic!("{text}: {e}")).value
}

fn number(text: &str) -> f64 {
    value(text).as_number().unwrap()
}

fn refusal(text: &str) -> String {
    match Formula::parse(text).and_then(|f| f.eval(&Toy)) {
        Ok(a) => panic!("{text} gave {}", a.value),
        Err(e) => {
            assert!(e.span.start <= e.span.end && e.span.end <= text.len(), "{text}: {:?}", e.span);
            assert!(text.get(e.span).is_some(), "{text}: the span cuts a letter");
            e.message
        }
    }
}

#[test]
fn converting_a_unit_is_as_exact_as_typing_the_si_value() {
    for i in 1..2000 {
        let x = f64::from(i);
        assert_eq!(number(&format!("{i} cm")), x / 100.0);
        assert_eq!(number(&format!("{i} ms")), x / 1000.0);
        assert_eq!(number(&format!("{i} deg")), x * std::f64::consts::PI / 180.0);
    }
    for (text, si) in [("0.02 ns", 2e-11), ("0.7 mm^2", 7e-7), ("1.1e3 km", 1.1e6), ("6.1 µC", 6.1e-6)] {
        assert_eq!(number(text), si, "{text}");
    }
    assert_eq!(number("1e-99999999999 km"), 0.0);
    assert_eq!(number("0.25 km"), 250.0);
    assert_eq!(number("36 km/h"), 10.0);
    // The micro sign and the Greek letter look the same.
    assert_eq!(number("5 \u{b5}m"), number("5 \u{3bc}m"));
}

#[test]
fn units_multiply_as_dimensions_do() {
    let same = |a: &str, b: &str| assert_eq!(value(a), value(b), "{a} and {b}");
    same("1 N", "1 kg m/s^2");
    same("1 J", "1 N m");
    same("1 J", "1 N·m");
    same("1 W", "1 J/s");
    same("1 V/m", "1 N/C");
    same("1 T", "1 N/A/m");
    same("2 m²", "2 m^2");
    same("3 s⁻¹", "3 Hz");
    same("(3, 4) m/s", "(3 m/s, 4 m/s)");
    same("sqrt(9 m^2)", "3 m");
    same("cbrt(8 m^3)", "2 m");
    same("(8 m^3)^(1/3)", "2 m");
    assert_eq!(value("6 N/m").dim, Unit::named("N").unwrap().dim.times(value("1 m").dim, -1).unwrap());
    // With spaces, m is the selected ball's mass.
    assert_eq!(value("6 N / m"), value("3 m/s^2"));
}

#[test]
fn the_order_of_operations_is_the_usual_one() {
    assert_eq!(number("1 + 2 * 3"), 7.0);
    assert_eq!(number("2 - 3 - 4"), -5.0);
    assert_eq!(number("12 / 3 / 2"), 2.0);
    assert_eq!(number("-3^2"), -9.0);
    assert_eq!(number("2^3^2"), 512.0);
    assert_eq!(number("2^-1"), 0.5);
    assert_eq!(number("0.5*m*v^2"), 25.0);
    assert_eq!(number("v.x + v.y"), 7.0);
    assert_eq!(number("abs(v)"), 5.0);
    assert_eq!(value("dot((1, 2) m, (3, 4) m)"), value("11 m^2"));
    assert_eq!(value("cross((1, 0), (0, 1))").as_vector(), Some(V3::Z));
}

#[test]
fn an_observer_covers_what_stands_before_it() {
    assert_eq!(value("v @ Truck"), value("(1, 4) m/s"));
    assert_eq!(value("0.5*m*v^2 @ truck"), value("17 J"));
    assert_eq!(value("(v @ Road) - (v @ Truck)"), value("(2, 0) m/s"));
    // The inner observer wins.
    assert_eq!(value("((v @ Road) - v) @ Truck"), value("(2, 0) m/s"));
    assert!(refusal("v @ Truck - v @ Road").contains("brackets"));
}

#[test]
fn an_answer_says_who_measured_it() {
    let ask = |t: &str| Formula::parse(t).unwrap().eval(&Toy).unwrap();
    let a = ask("v");
    assert!(a.assumed && a.by == vec![Observer::at(Id(0))]);
    let a = ask("K @ Truck");
    assert!(!a.assumed && a.by == vec![Observer::at(Id(1))]);
    let a = ask("m");
    assert!(!a.assumed && a.by.is_empty(), "mass is the same for everyone");
}

#[test]
fn nonsense_is_refused_with_a_reason() {
    for (text, part) in [
        ("1 m + 1 s", "add m and s"),
        ("v + m", "add m/s and kg"),
        ("(1 m, 2 s)", "differ in unit"),
        ("(1, 2 m)", "differ in unit"),
        ("sin(3 m)", "plain number"),
        ("3 parsec", "no unit called parsec"),
        ("3 mm/ss", "ss"),
        ("w*2", "quantity or variable"),
        ("Ball", "is an object"),
        ("r(Bal)", "Did you mean Ball?"),
        ("v @ Truk", "Did you mean Truck?"),
        ("sqr(4)", "Did you mean sqrt?"),
        ("3 + s", "is a unit"),
        ("2 K(Ball)", "Write *"),
        ("1 W/m^2 K", "not clear"),
        ("v*v", "dot(a, b)"),
        ("v^3", "only be squared"),
        ("(3 m) s", "already has a unit"),
        ("K(cm(Ball))", "only a point"),
        ("K(Truck)", "no mass"),
        ("2 m^2.5", "whole number"),
        ("cbrt(8 m^2)", "no cube root"),
        ("(1 m)^0.5", "cannot be raised"),
        ("", "missing"),
        ("3 +", "missing"),
        ("(1, 2", "close the bracket"),
        ("1 2", "not expected"),
        ("(1,2,3,4)", "two or three"),
        ("9e999", "too large"),
        ("r(\"Ball)", "quotation"),
        ("3 € 4", "no meaning"),
        ("((1 m)^100)^100", "raised"),
    ] {
        let message = refusal(text);
        assert!(message.contains(part), "{text}: {message}");
    }
}

#[test]
fn a_hostile_formula_cannot_exhaust_the_stack() {
    for text in ["(".repeat(100_000), "-".repeat(100_000), "1+".repeat(100_000), "2^".repeat(100_000)] {
        assert!(Formula::parse(&text).is_err());
    }
}

#[test]
fn a_printed_value_reads_back_to_the_same_bits() {
    let mut r = fs_core::Random::new(5);
    let dims = ["m", "kg", "N", "V/m", "kg m^2/s", "T", "kg m^2", "m s^-3", "A^2 K/mol", "s^-1"];
    for i in 0..3000 {
        let big = fs_core::math::pow(10.0, f64::from(i % 80 - 40));
        let x = v3(r.range(-1.0, 1.0) * big, r.range(-1.0, 1.0) / big, if i % 3 == 0 { -0.0 } else { 0.0 });
        let dim = value(&format!("1 {}", dims[i as usize % dims.len()])).dim;
        for v in [Value::vector(x, dim), Value::number(x.x, dim)] {
            let back = value(&v.to_string());
            let bits = |v: Value| v.as_vector().unwrap_or(V3::X * v.size()).to_array().map(f64::to_bits);
            assert_eq!((back.dim, bits(back)), (v.dim, bits(v)), "{v}");
        }
    }
}

#[test]
fn a_bound_formula_no_longer_needs_names() {
    let f = Formula::parse("abs(v(Ball) @ Truck) * gap").unwrap().bind(&Toy).unwrap();
    assert_eq!(f.eval(&Toy).unwrap().value.dim, value("1 m^2/s").dim);
    assert!(Formula::parse("v(Bat)").unwrap().bind(&Toy).is_err());
    fn fits_a_plot<T: Send + Sync + Clone>(_: &T) {}
    fits_a_plot(&f);
}
