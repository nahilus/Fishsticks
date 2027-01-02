//! Scripts make the same scenes as code, and a written scene reads back to the
//! same bits.

use fs_bodies::{Method, NewBody, Solid, World};
use fs_core::{Id, Observer, Spacetime, System, V3, v3};
use fs_scene::command::{
    Act, COMMANDS, Console, Formula, Value, View, play_script, read_script, write_script,
};
use fs_scene::{PRESETS, Scene, preset};

macro_rules! scripts {
    ($($name:literal),*) => { &[$(($name, include_str!(concat!("../scripts/", $name, ".txt")))),*] };
}

const SCRIPTS: &[(&str, &str)] = scripts![
    "truck",
    "drop",
    "skydiver",
    "boat",
    "spring",
    "pendulum",
    "orbit",
    "platform",
    "light-clock",
    "twins",
    "lightning",
    "crash",
    "field",
    "ship",
    "two-balls",
    "astronauts",
    "towed",
    "bouncing",
    "disc-and-hoop",
    "skaters",
    "beams",
    "slope",
    "stack",
    "belt",
    "bump",
    "race",
    "solar-system"
];

fn assert_same_scene(name: &str, a: &Scene, b: &Scene) {
    assert_eq!((&a.title, a.topic, &a.about), (&b.title, b.topic, &b.about), "{name}");
    assert_eq!(a.decor, b.decor, "{name}");
    assert_eq!((&a.view, a.centre, a.height), (&b.view, b.centre, b.height), "{name}");
    assert_eq!((&a.observers, &a.traced, &a.system), (&b.observers, &b.traced, &b.system), "{name}");
    assert_eq!((a.speed, a.lead, &a.looks), (b.speed, b.lead, &b.looks), "{name}");
    assert_eq!(a.world, b.world, "{name}");
    assert_eq!(a.world.digest(), b.world.digest(), "{name}");
}

fn built(id: &str) -> Scene {
    (preset(id).unwrap().build)()
}

#[test]
fn every_preset_has_a_script_that_makes_the_same_scene() {
    for p in PRESETS {
        let (_, text) =
            SCRIPTS.iter().find(|s| s.0 == p.id).unwrap_or_else(|| panic!("{} has no script", p.id));
        let (mut a, mut b) = ((p.build)(), read_script(text).unwrap_or_else(|e| panic!("{}: {e}", p.id)));
        assert_same_scene(p.id, &a, &b);
        a.world.run(500);
        b.world.run(500);
        assert_eq!(a.world.digest(), b.world.digest(), "{}", p.id);
    }
    assert_eq!(SCRIPTS.len(), PRESETS.len());
}

#[test]
fn an_echo_is_a_script_that_does_the_same() {
    for (name, text) in SCRIPTS {
        let first = play_script(text).unwrap();
        let again = play_script(&first.echo).unwrap_or_else(|e| panic!("{name}: {e}\n{}", first.echo));
        assert_same_scene(name, &first.scene, &again.scene);
        assert_eq!(first.echo, again.echo, "{name}");
    }
}

#[test]
fn a_running_scene_is_written_exactly() {
    for p in PRESETS {
        for steps in [0, 1, 700] {
            let mut s = (p.build)();
            s.world.run(steps);
            let text = write_script(&s).unwrap_or_else(|e| panic!("{}: {e}", p.id));
            let mut back = read_script(&text).unwrap();
            assert_same_scene(p.id, &s, &back);
            s.world.run(300);
            back.world.run(300);
            assert_eq!(s.world.digest(), back.world.digest(), "{} after {steps}", p.id);
        }
    }
}

#[test]
fn an_unusual_scene_is_written_exactly() {
    let mut w = World::new(Spacetime::Galilean, 0.003);
    w.set_method(Method::RungeKutta);
    w.constants_mut().g = 1e-3;
    let dented = Solid::plate(vec![v3(0.1, 0.0, 0.0), v3(1.3, 0.1, 0.0), v3(0.4, 0.9, 0.0)]);
    let plate = w.add(NewBody::new("at", 2.0, dented).angle(0.3).omega(-0.7), World::START, V3::X, V3::Y);
    let gone = w.add_free("gone", plate, V3::ONE.with_z(0.0), V3::ZERO);
    let hoop = Solid::Hoop { radius: 0.1 };
    let hoop =
        w.add(NewBody::new("1 hoop, \u{e9}t\u{e9} # 2", 1.0, hoop).charge(-1e-9), gone, V3::X, V3::X / 3.0);
    let square = Solid::rectangle(0.3, 0.7);
    let square = w.add(NewBody::new("m", 0.1, square), hoop, V3::Y, V3::X / 7.0);
    w.set_parent(plate, square);
    let corner = w.add_marker("system", plate, v3(-0.1, 0.0, 0.0));
    w.remove(gone);
    w.add_force(fs_bodies::Force::Gravity);
    w.add_force(fs_bodies::Force::Pivot { a: corner, b: hoop });
    w.run(50);
    let mut s = Scene::new("Odd names", None, "", w);
    s.view = Observer::centre_of_mass(System::new([hoop, square]));
    s.system = System::default();
    let text = write_script(&s).unwrap();
    assert_same_scene(&text, &s, &read_script(&text).unwrap());
}

/// Written now and later, it goes on with the same bits.
fn assert_saves_exactly(text: &str, steps: &[u64]) -> Scene {
    let first = play_script(text).unwrap_or_else(|e| panic!("{e}"));
    assert_same_scene("echo", &first.scene, &read_script(&first.echo).unwrap());
    let mut s = first.scene;
    for &n in steps {
        s.world.run(n);
        let text = write_script(&s).unwrap();
        let mut back = read_script(&text).unwrap();
        assert_same_scene(&text, &s, &back);
        let mut on = s.world.clone();
        on.run(100);
        back.world.run(100);
        assert_eq!(on.digest(), back.world.digest(), "{text}");
    }
    s
}

#[test]
fn things_at_rest_are_written_exactly() {
    // On a real Earth, with a second box on the first.
    let s = assert_saves_exactly(
        "scene \"rest\"\ncreate earth\n\
         create box low at (0, 0.25) m @ Ground -m 2 kg -width 1 m -height 0.5 m\n\
         create box steps at (0.1, 0.75) m @ Ground -m 1 kg -width 1 m -height 0.5 m\n\
         gravity\ncontact -bounce 0 -stick 0.5 -slide 0.4\n\
         contact low to \"steps\" -bounce 0 -stick 0.9 -slide 0.8\nsettle",
        &[0, 1, 200],
    );
    assert!(write_script(&s).unwrap().contains("state grip low to Earth -force 2"));
    let height = Formula::parse("r(\"steps\", Ground).y", &s.world).unwrap();
    let view = View { world: &s.world, system: &s.system, observer: &s.view, selected: None };
    assert!((height.value(&view).unwrap().size() - 0.75).abs() < 1e-6);
}

#[test]
fn a_moving_floor_and_a_slope_are_written_exactly() {
    let s = assert_saves_exactly(
        "scene \"belt\"\n\
         create observer Belt at (0, 0) m @ Start -v (2, 0) m/s @ Start\n\
         create observer Slope at (50, 0) m @ Start\n\
         create box load at (0, 0.25) m @ Start -m 2 kg -width 1 m -height 0.5 m\n\
         create disk wheel at (50, 0) m + turn((0, 0.3) m, 20 deg) @ Start -m 1 kg -r 0.3 m\n\
         gravity uniform (0, -9.8) m/s^2 from Start\n\
         floor on Belt -normal (0, 1) -bounce 0 -stick 0.5 -slide 0.4\n\
         floor on Slope -normal turn((0, 1), 20 deg) -bounce 0.3 -stick 0.6 -slide 0.5",
        &[1, 150, 600],
    );
    assert!(write_script(&s).unwrap().contains("state grip load -force 2 -point 0"));
}

#[test]
fn what_cannot_be_written_is_refused_and_not_lost() {
    let mut s = built("spring");
    let blue = s.world.find("Blue").unwrap();
    s.world.rename(blue, "red");
    assert!(write_script(&s).unwrap_err().contains("Rename one"));
    s.world.rename(blue, "a \"b\"");
    assert!(write_script(&s).is_err());
}

// ---- meaning ---------------------------------------------------------------

fn play(text: &str) -> Scene {
    read_script(text).unwrap_or_else(|e| panic!("{e}\n{text}"))
}

fn close(a: V3, b: V3, scale: f64) {
    assert!((a - b).length() < 1e-12 * scale, "{a} is not {b}");
}

#[test]
fn a_value_set_for_an_observer_is_measured_by_that_observer() {
    let fast = "scene \"fast\" minkowski -c 10 m/s\n\
        create ball a at (1, 0) m @ Start -v (3, 2) m/s @ Start -m 1 kg -r 1 cm\n\
        create ball b at (2, 1) m @ Start -v (-6, 1) m/s @ Start -m 2 kg -r 1 cm\n";
    let slow = fast.replace("minkowski -c 10 m/s", "galilean");
    for start in [fast, &slow] {
        for by in ["Start", "a", "b", "cm(a, b)"] {
            let s = play(&format!(
                "{start}create ball x at (3, 4) m @ {by} -v (5, -2) m/s @ {by} -m 1 kg -r 1 cm\n\
                 create observer o at (3, 4) m @ {by} -v (5, -2) m/s @ {by}\n\
                 create observer moved at (0, 0) m @ Start -v (1, 1) m/s @ Start\n\
                 set moved v = (5, -2) m/s @ {by}\n\
                 set moved r = (3, 4) m @ {by}\n"
            ));
            for x in ["x", "o", "moved"] {
                let see = |what: &str| {
                    let f = Formula::parse(&format!("{what}({x}) @ {by}"), &s.world).unwrap();
                    let view = View { world: &s.world, system: &s.system, observer: &s.view, selected: None };
                    f.value(&view).unwrap().as_vector().unwrap()
                };
                close(see("r"), v3(3.0, 4.0, 0.0), 5.0);
                close(see("v"), v3(5.0, -2.0, 0.0), 5.0);
            }
        }
        // Where and how fast may be told to two different observers.
        let s = play(&format!("{start}create ball x at (3, 4) m @ a -v (1, 2) m/s @ b -m 1 kg -r 1 cm"));
        let id = |n| s.world.find(n).unwrap();
        close(s.world.position(id("x")).by(id("a")).value, v3(3.0, 4.0, 0.0), 5.0);
        close(s.world.velocity(id("x")).by(id("b")).value, v3(1.0, 2.0, 0.0), 5.0);
    }
}

#[test]
fn light_given_to_a_moving_observer_has_that_momentum_for_them() {
    let s = play(
        "scene \"light\" minkowski -c 10 m/s\n\
         create observer o at (0, 0) m @ Start -v (6, 0) m/s @ Start\n\
         create particle x at (1, 2) m @ o -p (3, 4) kg m/s @ o -m 0 kg",
    );
    let id = |n| s.world.find(n).unwrap();
    close(s.world.momentum(id("x")).by(id("o")).value, v3(3.0, 4.0, 0.0), 5.0);
    close(s.world.position(id("x")).by(id("o")).value, v3(1.0, 2.0, 0.0), 5.0);
}

#[test]
fn a_formula_is_parsed_once_and_measured_at_any_moment() {
    let mut s = built("truck");
    let id = |n| s.world.find(n).unwrap();
    let (ball, truck, ground) = (id("Ball"), id("Truck"), id("Ground"));
    let height = Formula::parse("r.y @ Ground", &s.world).unwrap();
    let mv = Formula::parse("m*v - p", &s.world).unwrap();
    let mechanical = Formula::parse("K(system) + U(everything) @ Start", &s.world).unwrap();
    let by_truck = Formula::parse("v(ball, truck)", &s.world).unwrap();
    let view = |s: &Scene, f: &Formula| {
        let at = Observer::at(truck);
        f.value(&View { world: &s.world, system: &s.system, observer: &at, selected: Some(ball) }).unwrap()
    };
    let start = view(&s, &mechanical).size();
    for _ in 0..5 {
        s.world.run(100);
        let y = s.world.position(ball).by(ground).value.y;
        assert_eq!(view(&s, &height).as_number(), Some(y));
        assert_eq!(view(&s, &mv).size(), 0.0);
        assert_eq!(view(&s, &by_truck).as_vector(), Some(s.world.velocity(ball).by(truck).value));
    }
    assert!((view(&s, &mechanical).size() / start - 1.0).abs() < 1e-12);
    // Names were found when it was parsed.
    s.world.rename(ground, "Lawn");
    assert_eq!(view(&s, &height).to_string().split(' ').nth(1), Some("m"));
    s.world.remove(ground);
    let gone = height.value(&View {
        world: &s.world,
        system: &s.system,
        observer: &truck.into(),
        selected: Some(ball),
    });
    assert!(gone.unwrap_err().message.contains("not in the scene"));
}

#[test]
fn forces_are_measured_with_newtons_third_law() {
    let s = built("spring");
    let show = |t: &str| {
        let view = View { world: &s.world, system: &s.system, observer: &s.view, selected: None };
        Formula::parse(t, &s.world).unwrap().value(&view).unwrap()
    };
    assert_eq!(show("F(Red, Blue)"), show("-F(Blue, Red)"));
    assert_eq!(show("F(Red)"), show("m(Red)*a(Red)"));
    assert_eq!(show("abs(F(Red))"), show("6 N/m * 1 m"));
}

// ---- the console -----------------------------------------------------------

fn console() -> (Console, Scene) {
    let mut c = Console::default();
    // Here the truck is only an observer.
    let mut s = read_script(include_str!("passing_truck.txt")).unwrap();
    c.execute(&mut s, "view ground").unwrap();
    (c, s)
}

#[test]
fn the_documented_commands_work() {
    let (mut c, mut s) = console();
    c.here = Some(v3(1.0, 2.0, 0.0));
    let mut run = |line: &str| c.execute(&mut s, line).unwrap_or_else(|e| panic!("{line}: {e}"));
    let r = run("create ball here -r 0.25 -m 1");
    assert_eq!(r.echo, "create ball ball1 at (1, 2) m @ Ground -v (0, 0) m/s @ Ground -m 1 kg -r 0.25 m");
    assert_eq!(r.act, Act::World);
    assert_eq!(run("set ball1 v = (3 m/s, 4 m/s) @ truck").echo, "set ball1 v = (3, 4) m/s @ Truck");
    assert_eq!(run("show v(ball1) @ truck").echo, "v(ball1) @ truck = (3, 4) m/s relative to Truck");
    assert_eq!(run("show v(ball1)").echo, "v(ball1) = (11, 4) m/s relative to Ground (the camera)");
    assert_eq!(run("show m(ball1)").echo, "m(ball1) = 1 kg");
    assert_eq!(run("view truck").act, Act::Look);
    assert_eq!(run("arrow ball1 p").act, Act::Look);
    let plot = run("plot K(system) @ ground");
    assert!(matches!(plot.act, Act::Plot { text, .. } if text == "K(system) @ ground"));
    let plot = run("plot r(ball1).y @ ground against r(ball1).x @ ground");
    assert_eq!(plot.echo, "plot r(ball1).y @ ground against r(ball1).x @ ground");
    let Act::Plot { text, against: Some((_, along)), .. } = plot.act else { panic!() };
    assert_eq!((text.as_str(), along.as_str()), ("r(ball1).y @ ground", "r(ball1).x @ ground"));
    let Act::Law { id, system, observer } = run("law MOM-2 system(ball1, earth) @ ground").act else {
        panic!()
    };
    assert_eq!((id.as_str(), system.ids().len(), observer), ("MOM-2", 2, Observer::at(Id(2))));
    let r = run("create ball at -r(ball1) -v -v(ball1) -m 1 kg -r 1 m").echo;
    assert!(r.starts_with("create ball ball2 at (-1, -1, -0) m @ Truck -v (-3, -4, -0) m/s @ Truck"), "{r}");
    assert_eq!(run("run 10 s").act, Act::Run(10_000));
    assert_eq!(run("run 5 steps").act, Act::Run(5));
}

#[test]
fn every_listed_command_is_understood() {
    for (verb, usage, _) in COMMANDS {
        assert!(usage.starts_with(verb));
        let (mut c, mut s) = console();
        if let Err(e) = c.execute(&mut s, verb) {
            assert!(!e.message.contains("no command"), "{verb}: {e}");
        }
    }
    let (mut c, mut s) = console();
    // The examples themselves, in an order in which they make sense.
    for line in [
        "create ball at (0, 2) m @ Ground -v (3, 0) m/s @ Truck -m 1 kg -r 0.2 m",
        "set ball1 v = (3 m/s, 4 m/s) @ truck",
        "anchor ball1 to Ground",
        "let far = 2.4e11 m",
        "for i in 1 to 5: create ball at (i, 0) m -m 1 kg -r 0.2 m",
        "select ball1",
        "vector p = m*v",
        "arrow ball1 v.x",
        "show K(system) @ ground",
        "spring ball2 to ball3 -k 6 N/m",
        "rod ball3 to ball4",
        "drag on ball1 in Ground -k 0.27 kg/m",
        "field @ Start -E (5, 0) V/m -B (0, 0, 2) T",
        "collisions -bounce 0.8",
        "wall on Ground -normal (0, 1) -half 5 m -bounce 1",
        "remove force 3",
        "contact -bounce 0.2 -stick 0.5 -slide 0.4",
        "contact ball2 to ball3 -bounce 0.2 -stick 0.5 -slide 0.4",
        "floor on Ground -normal (0, 1) -bounce 0 -stick 0.5 -slide 0.4",
        "gravity uniform (0, -9.8) m/s^2 from Ground",
        "constant G = 1e-3 N m^2/kg^2",
        "remove force 1",
        "rename ball1 to \"Red ball\"",
        "remove \"Red ball\"",
        "state ball2 -p (1, 2) kg m/s",
        "settle",
    ] {
        c.execute(&mut s, line).unwrap_or_else(|e| panic!("{line}: {e}"));
    }
    write_script(&s).unwrap();
}

#[test]
fn a_refused_command_explains_itself_and_changes_nothing() {
    for (line, part) in [
        ("creat ball", "Did you mean create?"),
        ("create bal at (0, 0) m -m 1 kg -r 1 m", "Did you mean ball?"),
        ("create ball at (0, 0) m -r 1 m", "Say its mass with -m"),
        ("create ball at (0, 0) m -m 1 -r 1 m", "needs a unit, such as kg"),
        ("create ball at (0, 0) m -m 1 s -r 1 m", "Expected a value in kg, but this is in s"),
        ("create ball at (0, 0) m -m 0 kg -r 1 m", "Minkowski"),
        ("create ball at (0, 0) m -m -1 kg -r 1 m", "0 or more"),
        ("create ball at (0, 0) m -m 1 kg -r 0 m", "more than 0"),
        ("create ball at (0, 0, 1) m -m 1 kg -r 1 m", "flat"),
        ("create ball at 3 m -m 1 kg -r 1 m", "Expected a vector"),
        ("create ball at (1/0, 0) m -m 1 kg -r 1 m", "no finite value"),
        ("create ball at (0, 0) m -m 1 kg -r 1 m -colour 3", "no setting called colour"),
        ("create ball at (0, 0) m -m 1 kg -m 1 kg -r 1 m", "twice"),
        ("create ball Truck at (0, 0) m -m 1 kg -r 1 m", "already something called Truck"),
        ("create ball at (0, 0) m @ turning(Earth) -m 1 kg -r 1 m", "turning axes"),
        ("create ball here -m 1 -r 1", "no pointer"),
        ("create box at (0, 0) m -m 1 kg -width 1 m -height 1 m -angle 45", "such as rad"),
        ("create plate at (0, 0) m -m 1 kg -corners (0,0) m, (1,0) m", "at least three"),
        ("create plate at (0,0) -m 1 -corners (0,0), (4,0), (1,1), (0,4)", "no dents"),
        ("create point p on Truck at (0, 0) m", "only a marker"),
        ("create earth", "already has"),
        ("set Ground r = (1, 0) m", "fixed to its body"),
        ("set Start v = (1, 0) m/s", "stays"),
        ("set Ball w = 3", "no property"),
        ("set Ball v (1, 0) m/s", "Expected ="),
        ("anchor Truck to Ball", "depend on itself"),
        ("anchor Ground to Ball", "another anchor"),
        ("remove Start", "stays"),
        ("remove force 5", "4 forces"),
        ("gravity", "twice"),
        ("spring Earth to Ground -k 1 N/m", "same body"),
        ("spring Truck to Start -k 1 N/m", "Neither end"),
        ("drag on Ball in Truck", "either -b"),
        ("collisions -bounce 2", "from 0 to 1"),
        ("contact -bounce 0.5 -stick 0.5", "kinetic friction"),
        ("contact -bounce 0.5 -stick -1 -slide 0", "0 or more"),
        ("contact Ball to Ball -bounce 0 -stick 0 -slide 0", "touch itself"),
        ("contact Ball to Ground -bounce 0 -stick 0 -slide 0", "only a marker"),
        ("floor on Ground -normal (0, 0) -bounce 0 -stick 0 -slide 0", "points nowhere"),
        ("state grip Ball -force 1 -point 0 -press 1 N -rub 0 N", "not the number of a contact"),
        ("constant g = 9.8 m/s^2", "no constant"),
        ("constant m_e = 1", "no constant"),
        ("view Truk", "Did you mean Truck?"),
        ("arrow Ball K", "shows a vector"),
        ("plot v(Ball)", "Take a component"),
        ("plot v", "Nothing is selected"),
        ("show K(system) + 1 s", "add J and s"),
        ("show r(Ball) -x", "To subtract"),
        ("run 1e30 s", "too many"),
        ("run 3 m", "Expected a value in s"),
        ("let v = 3", "already has a meaning"),
        ("for i in 1 to 9999999: gravity", "whole number"),
        ("for i in 1 to 5000: settle", "at most"),
        ("for i in 1 to 3: create ball at (i, 0) m -m (2 - i) kg -r 1 cm", "with i = 2"),
        ("for i in 1 to 100: for j in 1 to 100: settle", "at most"),
        ("3 + 4", "starts with a word"),
        ("speed 0", "more than 0"),
    ] {
        let (mut c, mut s) = console();
        let before = s.clone();
        let e = c.execute(&mut s, line).expect_err(line);
        assert!(e.message.contains(part), "{line}: {}", e.message);
        assert!(line.get(e.span.clone()).is_some(), "{line}: {:?}", e.span);
        assert_same_scene(line, &before, &s);
    }
}

#[test]
fn fast_scenes_refuse_what_cannot_exist_there() {
    let start = "scene \"fast\" minkowski\ncreate ball a at (0,0) m -m 1 kg -r 1 m\n";
    for (line, part) in [
        ("gravity", "acts instantly"),
        ("create ball at (0, 0) m -m 1 kg -r 1 m -v (3e8, 0) m/s", "speed of light"),
        ("create particle at (0, 0) m -m 0 kg", "momentum"),
        ("create particle at (0, 0) m -m 0 kg -v (1, 0) m/s", "always c"),
        ("set a v = (0, 3e8) m/s", "speed of light"),
        ("constant c = 5 m/s", "part of the scene"),
    ] {
        let e = read_script(&format!("{start}{line}")).expect_err(line);
        assert!(e.line == 3 && e.error.message.contains(part), "{line}: {e}");
    }
}

#[test]
fn removing_something_forgets_it_everywhere() {
    let (mut c, mut s) = console();
    for line in ["view Ball", "select Ball", "system Ball", "remove Ball"] {
        c.execute(&mut s, line).unwrap();
    }
    assert_eq!((s.view.clone(), c.selected), (World::START.into(), None));
    assert!(s.system.is_empty() && s.traced.is_empty());
    c.execute(&mut s, "remove Truck").unwrap();
    assert!(s.decor.iter().all(|d| s.world.name(d.anchor) == "Ground"));
    assert!(c.execute(&mut s, "show K(system)").unwrap_err().message.contains("no bodies"));
    write_script(&s).unwrap();
}

#[test]
fn a_script_runs_and_reports_the_line_of_a_mistake() {
    let text = SCRIPTS[1].1.to_string() + "run 1 s\nplot r(Ball).y @ Ground\n";
    let played = play_script(&text).unwrap();
    assert_eq!(played.scene.world.step_number(), 1000);
    assert_eq!(played.acts.len(), 1);
    let e = read_script("scene \"x\"\n\n# fine\nabout \"a \\\n   b\"\ncreate moon\n").unwrap_err();
    assert_eq!(e.line, 6);
    assert!(read_script("run 2e6 steps").is_err());
    assert!(read_script("undo").is_err());
}

#[test]
fn loops_cannot_be_nested_without_end() {
    let (mut c, mut s) = console();
    let e = c.execute(&mut s, &("for i in 1: ".repeat(5000) + "settle")).unwrap_err();
    assert!(e.message.contains("Too many loops"));
    c.execute(&mut s, &("for i in 1: ".repeat(8) + "settle")).unwrap();
}

#[test]
fn a_loop_puts_back_the_name_it_borrowed() {
    let (mut c, mut s) = console();
    c.execute(&mut s, "let i = 7 kg").unwrap();
    c.execute(&mut s, "for i in 1 to 3: settle").unwrap();
    assert_eq!(c.execute(&mut s, "show i").unwrap().echo, "i = 7 kg");
    let seven: Value = Formula::parse("7 kg", &s.world)
        .unwrap()
        .value(&View { world: &s.world, system: &s.system, observer: &s.view, selected: None })
        .unwrap();
    assert_eq!(seven.to_string(), "7 kg");
}
