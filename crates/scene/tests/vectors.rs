//! Vectors defined by formula, as they are drawn.

use fs_core::{Anchor, Id, Observer, V3, v3};
use fs_scene::command::{Console, View, read_script, write_script};
use fs_scene::{Drawn, Scene, Vectors, trembles};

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

fn draw(s: &Scene, all: &Vectors, i: usize, on: Option<Id>) -> Drawn {
    all.arrow(i).and_then(|a| a.draw(&view(s, on))).unwrap_or_else(|e| panic!("{i}: {e}"))
}

/// What a single definition draws on the ball, and its unit.
fn drawn(text: &str) -> (V3, String) {
    let s = scene(&format!("vector {text}"));
    let d = draw(&s, &s.vectors, 0, ball(&s));
    (d.value.as_vector().unwrap(), d.value.dim.to_string())
}

fn refusal(s: &Scene, text: &str) -> String {
    let mut v = s.vectors.clone();
    let e = v.define(text, None, &view(s, None)).expect_err(text);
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
    let at = |i| draw(&s, &s.vectors, i, ball(&s)).value.as_vector().unwrap();
    // The parts are vectors, so together they are v again.
    assert_eq!((at(2), at(3)), (v3(3.0, 4.0, 0.0), v3(6.0, 8.0, 0.0)));

    let mut v = s.vectors.clone();
    v.define("across = 2*v.x", Some(0), &view(&s, None)).unwrap();
    assert_eq!(draw(&s, &v, 3, ball(&s)).value.as_vector(), Some(v3(12.0, 8.0, 0.0)));
    for text in ["across = sum", "across = across + v", "other = v.x", "across = F.x"] {
        let mut v = s.vectors.clone();
        v.define(text, Some(0), &view(&s, None)).expect_err(text);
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
        v.define(text, None, &view(&s, None)).unwrap_or_else(|e| panic!("{text}: {e}"));
        let v = Vectors::default().with(&v, &s.world);
        let suits = |id| v.arrow(0).unwrap().suits(id, &view(&s, None));
        ((suits(ball), suits(bat)), draw(&s, &v, 0, Some(ball)).from)
    };
    assert_eq!(place("v"), ((true, true), Anchor::At(ball)));
    assert_eq!(place("(1, 0) m/s"), ((true, true), Anchor::At(ball)));
    // About one object, whatever it is ticked on, and offered only there.
    assert_eq!(place("v(Bat)"), ((false, true), Anchor::At(bat)));
    assert_eq!(place("m(Ball)*v(Bat)"), ((true, true), Anchor::At(bat)));
    // A place is drawn from where it is measured.
    let road = s.view.anchor.clone();
    assert_eq!(place("r"), ((true, true), road.clone()));
    assert_eq!(place("r.x"), ((true, true), road));
    assert_eq!(place("r(Ball, Bat)"), ((true, true), Anchor::At(bat)));
    assert!(matches!(place("p(everything)"), ((true, true), Anchor::CentreOfMass(_))));
}

#[test]
fn axes_that_turn_are_turned_back_for_the_viewer() {
    let mut s = scene("set Bat omega = 1 rad/s\nset Bat angle = 0.5 rad\nvector v(Ball) @ turning(Bat)");
    let bat = s.world.find("Bat").unwrap();
    // The arrow is the same thing in the world, whoever's axes it is written in.
    let by_bat = |s: &Scene| draw(s, &s.vectors, 0, None).value.as_vector().unwrap();
    let turned = s.world.velocity(ball(&s).unwrap()).by(Observer::turning_with(bat)).value;
    let fixed = by_bat(&s);
    assert!((fixed.length() - turned.length()).abs() < 1e-12);
    assert!((fixed - fs_core::math::turn(turned, 0.5)).length() < 1e-12);
    s.view = Observer::turning_with(bat);
    assert!((by_bat(&s) - turned).length() < 1e-12);
}

fn commands(s: &Scene) -> Vec<String> {
    let text = write_script(s).unwrap();
    text.lines().filter(|l| l.starts_with("vector") || l.starts_with("arrow")).map(str::to_owned).collect()
}

#[test]
fn what_is_drawn_is_saved_with_the_scene() {
    let s = scene(
        "let k = 3 N/m\nvector half = 0.5*v\nvector unused = 2*v\narrow Ball pull = -k*r\n\
         arrow Bat sum = half + v\narrow Ball r(Ball, Bat)\nrename Bat to \"Big bat\"\narrow Ball 2*v -v # why",
    );
    let lines = commands(&s);
    let k = fs_scene::command::Value::number(3.0, unit("N/m"));
    let pull = format!("vector pull = -({k})*r");
    assert_eq!(
        lines,
        [
            "vector half = 0.5*v",
            &pull,
            "vector sum = half + v",
            "vector r(Ball, \"Big bat\")",
            "vector 2*v -v",
            "arrow Ball pull",
            "arrow \"Big bat\" sum",
            "arrow Ball r(Ball, \"Big bat\")",
            "arrow Ball 2*v -v",
        ]
    );
    assert_eq!(commands(&read_script(&write_script(&s).unwrap()).unwrap()), lines);
}

#[test]
fn a_list_works_in_every_scene() {
    let s = scene("");
    let mut shelf = Vectors::default();
    for text in ["p = m*v", "gap = r(Ball, Bat)", "twice = 2*gap", "v.x"] {
        shelf.define(text, None, &view(&s, None)).unwrap();
    }
    shelf.remove(0, &view(&s, None)).unwrap();
    // Kept from one visit to the next, colours too.
    let shelf = Vectors::stored(&shelf.store());
    let typed: Vec<_> = shelf.iter().map(|v| (v.typed(), v.colour)).collect();
    assert_eq!(typed, [("gap = r(Ball, Bat)".into(), 1), ("twice = 2*gap".into(), 2), ("v.x".into(), 3)]);
    assert_eq!(Vectors::stored("nonsense\n1 = \n2 v.x\n3 v.x\nx y").store(), "2 v.x\n");

    // One scene has the objects, and another has not.
    let here = s.vectors.with(&shelf, &s.world);
    assert_eq!(draw(&s, &here, 1, ball(&s)).value.as_vector(), Some(v3(4.0, 6.0, 0.0)));
    let other =
        read_script("scene \"y\"\ncreate ball Red at (0, 0) m -v (1, 0) m/s -m 1 kg -r 1 m\nvector v.x")
            .unwrap();
    let there = other.vectors.with(&shelf, &other.world);
    let red = other.world.find("Red").unwrap();
    let suits = |i| there.arrow(i).unwrap().suits(red, &view(&other, None));
    // The scene's own v.x stands for the one in the list.
    assert_eq!((0..3).map(suits).collect::<Vec<_>>(), [false, false, true]);
    let said = there.arrow(0).unwrap().draw(&view(&other, Some(red))).unwrap_err();
    assert!(said.message.contains("There is no object called Ball"), "{said}");
}

#[test]
fn a_part_is_told_from_a_whole() {
    for (text, part) in [("v.x", Some(0)), ("m*v.y", Some(1)), ("v", None), ("v*(r.x/(1 m))", None)] {
        let s = scene(&format!("vector {text}"));
        assert_eq!(s.vectors.arrow(0).unwrap().part(&view(&s, ball(&s))), part, "{text}");
    }
}

fn unit(text: &str) -> fs_scene::command::Dim {
    let s = scene("");
    let f = fs_scene::command::Formula::parse(&format!("1 {text}"), &s.world).unwrap();
    f.value(&view(&s, None)).unwrap().dim
}

#[test]
fn a_vector_goes_when_its_object_does() {
    let s = scene(
        "vector gap = r(Ball, Bat)\nvector more = 2*gap\nvector v\narrow Bat v\narrow Ball v\nremove Bat",
    );
    assert_eq!(s.vectors.iter().map(|v| v.key()).collect::<Vec<_>>(), ["v"]);
    assert_eq!(s.arrows, [("v".to_owned(), ball(&s).unwrap())]);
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
