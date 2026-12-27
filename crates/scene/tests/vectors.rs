//! Vectors defined by formula, as they are drawn.

use fs_core::{Anchor, Id, Observer, V3, v3};
use fs_scene::command::{Console, View, read_script, write_script};
use fs_scene::{Scene, Vectors, trembles};

const SCENE: &str = "scene \"x\"\n\
    create observer Road at (0, 0) m -v (0, 0) m/s\n\
    create observer Truck at (0, 0) m -v (1, 0) m/s @ Road\n\
    create ball Ball at (3, 4) m @ Road -v (3, 4) m/s @ Road -m 2 kg -r 0.1 m\n\
    create ball Bat at (1, 1) m @ Road -v (0, 0) m/s @ Road -m 5 kg -r 0.1 m\n\
    view Road\n";

fn scene(more: &str) -> Scene {
    read_script(&format!("{SCENE}{more}")).unwrap_or_else(|e| panic!("{more}: {e}"))
}

fn view(s: &Scene, selected: Option<Id>) -> View<'_> {
    View { world: &s.world, system: &s.system, observer: &s.view, selected }
}

fn ball(s: &Scene) -> Option<Id> {
    s.world.find("Ball")
}

/// What a single definition draws on the ball, and its unit.
fn drawn(text: &str) -> (V3, String) {
    let s = scene(&format!("vector {text}"));
    let d = s.vectors.draw(0, &view(&s, ball(&s))).unwrap_or_else(|e| panic!("{text}: {e}"));
    (d.value.as_vector().unwrap(), d.value.dim.to_string())
}

fn refusal(s: &Scene, text: &str) -> String {
    let mut v = s.vectors.clone();
    let e = v.define(text, None, None, &view(s, None)).expect_err(text);
    assert!(text.get(e.span.clone()).is_some(), "{text}: {:?}", e.span);
    assert_eq!(v, s.vectors, "{text} changed something");
    e.message
}

#[test]
fn a_part_of_a_vector_points_along_its_axis() {
    for (text, x, y) in [
        ("v.x", 3.0, 0.0),
        ("v.y", 0.0, 4.0),
        ("-v.y", 0.0, -4.0),
        ("m*v.x", 6.0, 0.0),
        ("v.x*m/(4 kg)", 1.5, 0.0),
        ("v.x @ Truck", 2.0, 0.0),
        ("v.x - 1 m/s", 2.0, 0.0),
        ("(v.x, v.y)", 3.0, 4.0),
        ("(v.x, 0)", 3.0, 0.0),
        ("abs(v)*(1, 0)", 5.0, 0.0),
    ] {
        assert_eq!(drawn(text).0, v3(x, y, 0.0), "{text}");
    }
}

#[test]
fn a_vector_can_be_given_a_name() {
    assert_eq!(drawn("p = m*v"), (v3(6.0, 8.0, 0.0), "kg m/s".into()));
    assert_eq!(drawn("p=m*v").0, v3(6.0, 8.0, 0.0));
    assert_eq!(drawn("p.x = m*v.x").0, v3(6.0, 0.0, 0.0));
    assert_eq!(drawn("half = 0.5*v").0, v3(1.5, 2.0, 0.0));
    let s = scene("vector p = m*v\nvector v.x");
    let labels: Vec<String> = s.vectors.iter().map(|v| v.label(&s.world)).collect();
    assert_eq!(labels, ["p", "v.x"]);
}

#[test]
fn vectors_are_made_from_other_vectors() {
    let s = scene("vector across = v.x\nvector up = v.y\nvector sum = across + up\nvector twice = 2*sum");
    let at = |i| s.vectors.draw(i, &view(&s, ball(&s))).unwrap().value.as_vector().unwrap();
    // The parts are vectors, so together they are v again.
    assert_eq!((at(2), at(3)), (v3(3.0, 4.0, 0.0), v3(6.0, 8.0, 0.0)));

    let mut v = s.vectors.clone();
    v.define("across = 2*v.x", None, Some(0), &view(&s, None)).unwrap();
    assert_eq!(v.draw(3, &view(&s, ball(&s))).unwrap().value.as_vector(), Some(v3(12.0, 8.0, 0.0)));
    for text in ["across = sum", "across = across + v", "other = v.x", "across = F.x"] {
        let mut v = s.vectors.clone();
        v.define(text, None, Some(0), &view(&s, None)).expect_err(text);
        assert_eq!(v, s.vectors);
    }
    assert!(v.remove(0, &view(&s, None)).unwrap_err().message.contains("sum is made from this"));
    v.remove(3, &view(&s, None)).unwrap();
    v.remove(2, &view(&s, None)).unwrap();
    v.remove(0, &view(&s, None)).unwrap();
    assert_eq!(v.iter().count(), 1);

    let mut c = Console::default();
    let mut s = s;
    assert!(c.execute(&mut s, "show abs(sum(Ball))").is_err());
    c.execute(&mut s, "select Ball").unwrap();
    assert!(c.execute(&mut s, "show abs(sum)").unwrap().echo.contains("= 5 m/s"));
}

#[test]
fn what_cannot_be_drawn_is_explained() {
    let s = scene("vector u = v");
    for (text, part) in [
        ("K", "this is a number"),
        ("m", "this is a number"),
        ("v.x*v.y", "this is a number"),
        ("v.x^2", "this is a number"),
        ("v.x + v.y", "(v.x, v.y)"),
        ("v + m", "Cannot add"),
        ("v*v", "dot(a, b)"),
        ("p = 2*v", "Choose another name"),
        ("p.x = v.x", "Choose another name"),
        ("sin = v", "already has a meaning"),
        ("c = v", "already has a meaning"),
        ("two words = v", "one word"),
        ("= v", "one word"),
        ("q1 = ", "missing"),
        ("", "missing"),
        ("spede", "There is no"),
        ("v(Bal)", "Did you mean Ball?"),
        ("u = 2*v", "already a vector called u"),
        ("here", "There is no"),
        ("v + (v @ turning(Ball))", "mixes axes"),
    ] {
        let said = refusal(&s, text);
        assert!(said.contains(part), "{text}: {said}");
    }
}

#[test]
fn an_arrow_starts_where_it_belongs() {
    let s = scene("");
    let (ball, bat) = (ball(&s).unwrap(), s.world.find("Bat").unwrap());
    let place = |text: &str| {
        let mut v = Vectors::default();
        v.define(text, None, None, &view(&s, None)).unwrap_or_else(|e| panic!("{text}: {e}"));
        let over = v.over(0, &[ball, bat]);
        let from = v.draw(0, &view(&s, over[0])).unwrap().from;
        (over.len(), from)
    };
    assert_eq!(place("v"), (2, Anchor::At(ball)));
    assert_eq!(place("(1, 0) m/s"), (2, Anchor::At(ball)));
    assert_eq!(place("v(Bat)"), (1, Anchor::At(bat)));
    assert_eq!(place("m(Ball)*v(Bat)"), (1, Anchor::At(bat)));
    // A place is drawn from where it is measured.
    let road = s.view.anchor.clone();
    assert_eq!(place("r"), (2, road.clone()));
    assert_eq!(place("r.x"), (2, road));
    assert_eq!(place("r(Ball, Bat)"), (1, Anchor::At(bat)));
    assert!(matches!(place("p(everything)"), (1, Anchor::CentreOfMass(_))));
}

#[test]
fn axes_that_turn_are_turned_back_for_the_viewer() {
    let mut s = scene("set Bat omega = 1 rad/s\nset Bat angle = 0.5 rad\nvector v(Ball) @ turning(Bat)");
    let bat = s.world.find("Bat").unwrap();
    // The arrow is the same thing in the world, whoever's axes it is written in.
    let by_bat = |s: &Scene| s.vectors.draw(0, &view(s, None)).unwrap().value.as_vector().unwrap();
    let turned = s.world.velocity(ball(&s).unwrap()).by(Observer::turning_with(bat)).value;
    let fixed = by_bat(&s);
    assert!((fixed.length() - turned.length()).abs() < 1e-12);
    assert!((fixed - fs_core::math::turn(turned, 0.5)).length() < 1e-12);
    s.view = Observer::turning_with(bat);
    assert!((by_bat(&s) - turned).length() < 1e-12);
}

#[test]
fn vectors_are_saved_with_the_scene() {
    let s = scene(
        "let k = 3 N/m\nvector pull = -k*r\nvector p = m*v\narrow Ball half = 0.5*pull\nvector r(Ball, Bat)\n\
         rename Bat to \"Big bat\"\nvector 2*v -v # a comment",
    );
    let lines: Vec<String> = s.vectors.iter().map(|v| v.command(&s.world)).collect();
    assert_eq!(
        lines,
        [
            "vector pull = -(3 kg/s^2)*r",
            "vector p = m*v",
            "arrow Ball half = 0.5*pull",
            "vector r(Ball, \"Big bat\")",
            "vector 2*v -v"
        ]
        .map(|l| l.replace("kg/s^2", &fs_scene::command::Value::number(3.0, unit("N/m")).to_string()[2..]))
    );
    let again = read_script(&write_script(&s).unwrap()).unwrap();
    let mut back: Vec<String> = again.vectors.iter().map(|v| v.command(&again.world)).collect();
    let mut lines = lines;
    back.sort();
    lines.sort();
    assert_eq!(back, lines);
}

fn unit(text: &str) -> fs_scene::command::Dim {
    let s = scene("");
    let f = fs_scene::command::Formula::parse(&format!("1 {text}"), &s.world).unwrap();
    f.value(&view(&s, None)).unwrap().dim
}

#[test]
fn a_vector_goes_when_its_object_does() {
    let s = scene("vector gap = r(Ball, Bat)\nvector more = 2*gap\nvector v\narrow Bat v\nremove Bat");
    let left: Vec<String> = s.vectors.iter().map(|v| v.command(&s.world)).collect();
    assert_eq!(left, ["vector v"]);
}

#[test]
fn definitions_that_double_have_an_end() {
    let mut text = String::from("vector a0 = v\n");
    for i in 0..30 {
        text += &format!("vector a{} = a{i} + a{i}\n", i + 1);
    }
    let e = read_script(&format!("{SCENE}{text}")).unwrap_err();
    assert!(e.error.message.contains("too long"), "{e}");
}

#[test]
fn rounding_is_not_drawn() {
    let (speed, push) = (unit("m/s"), unit("N"));
    assert!(trembles(V3::X * 1e-15, speed, 1.0, 50.0, 1.0));
    assert!(!trembles(V3::X * 0.1, speed, 1.0, 50.0, 1.0));
    assert!(trembles(V3::X * 1e-12, push, 1.0, 50.0, 1.0));
    // A planet's year in a minute: slow on screen in metres, not in the picture.
    assert!(!trembles(V3::X * 3e4, speed, 6e24, 1e-9, 5e5));
}
