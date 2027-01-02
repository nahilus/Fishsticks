//! Icons, painted as lines so that they are sharp at any size and need no
//! picture files.

use crate::theme;
use eframe::egui::{self, Color32, CursorIcon, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, Vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Menu,
    Eye,
    Undo,
    Redo,
    Arrows,
    Info,
    Close,
    Enlarge,
    Play,
    Pause,
    Back,
    Forward,
    Restart,
    Turn,
    Learn,
    Laws,
    Notebook,
    Ask,
    Energy,
    Plots,
    Details,
    Copy,
    Bin,
    Ball,
    Tennis,
    Box,
    Beam,
    Disc,
    Hoop,
    Triangle,
    Hexagon,
    Spring,
    String,
    Car,
    Truck,
    Rod,
    Pin,
    Wind,
    Speaker,
    Wall,
    Cold,
    Room,
    Fine,
    Frequency,
    HeldEnd,
    FreeEnd,
    OpenEnd,
    HandEnd,
    HeldRight,
    FreeRight,
    OpenRight,
    HandRight,
    Join,
    Flame,
    Ice,
    Copper,
    Glass,
    Wood,
    Lift,
    Wing,
    Positive,
    Negative,
    Metal,
    Magnet,
    Coil,
    Electromagnet,
    Wire,
    Bubble,
    ElectricLines,
    MagneticLines,
    Map,
    Person,
    Ambulance,
    Compass,
    Phone,
    Bulb,
    Boat,
    Laser,
    Lamp,
    Beams,
    Prism,
    HalfDisc,
    Lens,
    Mirror,
    HollowMirror,
    Card,
    Across,
    Along,
    Mixed,
    Filter,
    Slits,
    SlitWidth,
    SlitGap,
    Wavelength,
    Telescope,
    Angle,
    Block,
    Can,
    Top,
    Ramp,
    Domino,
    Resize,
    Spin,
    Press,
    Strobe,
    Around,
    Scenes,
    Hill,
    Pit,
    Clock,
    Hump,
    Bowl,
    Spread,
    Camera,
    HalfMirror,
    Rough,
    Dust,
    AlphaRays,
    BetaRays,
    GammaRays,
    Neutron,
    Sheet,
    Planet,
    Ringed,
    Star,
    Hole,
    Dead,
    Rock,
    Effects,
}

impl Icon {
    /// Strokes in a square of 24 by 24, y downwards. `M` starts a line and more
    /// pairs continue it. `Z` closes it, and `F` closes and fills it. After `O`
    /// comes a circle, x y r, and `D` is a filled one. `A` adds an arc to the
    /// line: x y r, from and to in degrees, clockwise from the right.
    fn drawing(self) -> &'static str {
        match self {
            Self::Menu => "M 4 7 20 7 M 4 12 20 12 M 4 17 20 17",
            Self::Eye => "M A 12 19 11.4 -142 -38 M A 12 5 11.4 142 38 O 12 12 3.2",
            Self::Undo => "M 8.5 4.5 4 9 8.5 13.5 M 4 9 14 9 A 14 14 5 -90 90 M 14 19 9 19",
            Self::Redo => "M 15.5 4.5 20 9 15.5 13.5 M 20 9 10 9 A 10 14 5 -90 -270 M 10 19 15 19",
            Self::Arrows => "M 5 19 19 5 M 11 5 19 5 19 13 D 5 19 1.4",
            Self::Info => "O 12 12 8.5 M 12 11.2 12 16.5 M 12 7.2 12 8.2",
            Self::Enlarge => "M 14 4 20 4 20 10 M 20 4 13.5 10.5 M 10 20 4 20 4 14 M 4 20 10.5 13.5",
            Self::Close => "M 6 6 18 18 M 18 6 6 18",
            Self::Play => "M 8 5 19 12 8 19 F",
            Self::Pause => "M 7 5.5 10 5.5 10 18.5 7 18.5 F M 14 5.5 17 5.5 17 18.5 14 18.5 F",
            Self::Back => "M 7 6 7 18 M 17 6 10 12 17 18 F",
            Self::Forward => "M 17 6 17 18 M 7 6 14 12 7 18 F",
            Self::Restart => "M A 12 12.5 7.5 -60 220 M 11 2.5 15.7 6 11.5 10",
            Self::Turn => "M A 12 13 8.5 -160 60 M 1 6.5 4 11 9.5 9",
            Self::Learn => "M 2 9.5 12 5 22 9.5 12 14 Z M 6 11.5 6 16.5 A 12 11 8.2 138 42 M 18 16.5 18 11.5",
            Self::Laws => {
                "M 12 4 12 20 M 8 20 16 20 M 5 7 19 7 M 5 7 2.2 14 7.8 14 Z M 19 7 16.2 14 21.8 14 Z"
            }
            Self::Notebook => {
                "M 5 3.5 19 3.5 19 20.5 5 20.5 Z M 8.5 3.5 8.5 20.5 M 11.5 8.5 16 8.5 M 11.5 12.5 16 12.5"
            }
            Self::Ask => "M A 12 9 4.6 -170 62 M 14.2 13 12 15 12 16.8 M 12 20 12 20.6",
            Self::Energy => "M 13.5 3 6 13.5 11.5 13.5 10.5 21 18 10.5 12.5 10.5 Z",
            Self::Plots => "M 4 4 4 20 20 20 M 7 16 11 10.5 14.5 13 20 5.5",
            Self::Details => {
                "M 3 7.5 12 7.5 O 15 7.5 2.8 M 18 7.5 21 7.5 M 3 16.5 6 16.5 O 9 16.5 2.8 M 12 16.5 21 16.5"
            }
            Self::Copy => "M 9 9 20 9 20 20 9 20 Z M 6 15 4 15 4 4 15 4 15 6",
            Self::Bin => {
                "M 4 7 20 7 M 9 7 9 4 15 4 15 7 M 6 7 7 20 17 20 18 7 M 10 11 10 16.5 M 14 11 14 16.5"
            }
            Self::Ball => "D 12 12 8.5 M A 12 12 5.4 190 255",
            Self::Tennis => "D 12 12 8.5 M A 3 12 7 -52 52 M A 21 12 7 128 232",
            Self::Box => "M 4.5 4.5 19.5 4.5 19.5 19.5 4.5 19.5 F",
            Self::Beam => "M 1.5 9.5 22.5 9.5 22.5 14.5 1.5 14.5 F",
            Self::Disc => "D 12 12 8.5 M 12 12 12 5.5",
            Self::Hoop => "O 12 12 8.5 O 12 12 6",
            Self::Triangle => "M 12 3.5 21.5 19.5 2.5 19.5 F",
            Self::Hexagon => "M 12 3 19.8 7.5 19.8 16.5 12 21 4.2 16.5 4.2 7.5 F",
            Self::Spring => "M 2 12 5 12 6.5 6 9.5 18 12.5 6 15.5 18 17.5 12 22 12",
            Self::String => "D 5 5 2 M 5 5 7 11 10 15 14 17 19 19 D 19 19 2.6",
            Self::Car => {
                "M 2 11 6 10.5 8.5 6.5 15.5 6.5 18 10.5 22 11.5 22 16.5 2 16.5 F D 7 17 2.5 D 17 17 2.5"
            }
            Self::Truck => {
                "M 1.5 5 14.5 5 14.5 16.5 1.5 16.5 F M 16 8.5 19.5 8.5 22.5 12.5 22.5 16.5 16 16.5 F D 6 17.5 2.4 D 18.5 17.5 2.4"
            }
            Self::Rod => "M 6.6 17.4 17.4 6.6 O 5 19 2.4 O 19 5 2.4",
            Self::Pin => "O 12 9 5 M 12 14 12 21 D 12 9 1.8",
            Self::Wind => "M 2 9 13 9 A 13 6 3 90 -120 M 2 13 18 13 A 18 16 3 -90 120 M 4 17 11 17",
            Self::Speaker => "M 3 9 7 9 12 4.5 12 19.5 7 15 3 15 F M A 12 12 4.5 -45 45 M A 12 12 8.5 -45 45",
            Self::Wall => "M 8 2.5 16 2.5 16 21.5 8 21.5 F M 8 9 16 9 M 8 15 16 15 M 12 9 12 15",
            Self::Cold => {
                "M 12 2.5 12 21.5 M 3.8 7.2 20.2 16.8 M 20.2 7.2 3.8 16.8 M 9.5 4 12 6.5 14.5 4 M 9.5 20 12 17.5 14.5 20"
            }
            Self::Room => {
                "M 3.5 5 20.5 5 20.5 19 3.5 19 Z M A 12 12 2.5 0 360 M A 12 12 5 -40 40 M A 12 12 5 140 220"
            }
            Self::Fine => {
                "M 3.5 3.5 20.5 3.5 20.5 20.5 3.5 20.5 Z M 9.2 3.5 9.2 20.5 M 14.8 3.5 14.8 20.5 M 3.5 9.2 20.5 9.2 M 3.5 14.8 20.5 14.8"
            }
            Self::Frequency => "M 2 12 A 5.3 12 3.3 180 360 A 12 12 3.3 180 0 A 18.7 12 3.3 180 360",
            Self::HeldEnd => "M 2 3 7 3 7 21 2 21 F M 7 12 22 12",
            Self::FreeEnd => "M 6 2 6 22 M 9.5 12 22 12 O 6 12 3.4",
            Self::OpenEnd => "M 22 12 3 12 M 8 7 3 12 8 17",
            Self::HandEnd => "M 6 3 6 21 M 3 6 6 3 9 6 M 3 18 6 21 9 18 M 9 12 22 12 D 6 12 2.6",
            Self::HeldRight => "M 17 3 22 3 22 21 17 21 F M 17 12 2 12",
            Self::FreeRight => "M 18 2 18 22 M 14.5 12 2 12 O 18 12 3.4",
            Self::OpenRight => "M 2 12 21 12 M 16 7 21 12 16 17",
            Self::HandRight => "M 18 3 18 21 M 15 6 18 3 21 6 M 15 18 18 21 21 18 M 15 12 2 12 D 18 12 2.6",
            Self::Join => "M 2 12 12 12 M 12 9.5 22 9.5 22 14.5 12 14.5 F",
            Self::Flame => {
                "M 12 2.5 15.5 7 18 11.5 18.5 15 A 12 15 6.5 0 180 M 5.5 15 6.5 11 8.5 8 9.5 10.5 12 2.5 M A 12 17 2.8 -160 160"
            }
            Self::Ice => {
                "M 12 3 12 21 M 4.2 7.5 19.8 16.5 M 19.8 7.5 4.2 16.5 M 9.5 4.5 12 7 14.5 4.5 M 9.5 19.5 12 17 14.5 19.5"
            }
            Self::Copper => "M 3 14.5 7 7 21 7 17 14.5 F M 3 14.5 3 18 17 18 17 14.5 M 17 18 21 10.5 21 7",
            Self::Glass => "M 5 3.5 19 3.5 19 20.5 5 20.5 Z M 8 11 13 6 M 9 15.5 16 8.5",
            Self::Wood => "M 3.5 5 20.5 5 20.5 19 3.5 19 F M 3.5 9.5 13 9.5 M 9 14.5 20.5 14.5",
            Self::Lift => "M 5 20.5 5 3.5 19 3.5 19 20.5 Z M 12 17 12 7.5 M 8.5 11 12 7.5 15.5 11",
            Self::Wing => "M 2.5 8 6 6.5 21.5 15.5 4 11.5 F",
            Self::Positive => "O 12 12 8.5 M 12 7.5 12 16.5 M 7.5 12 16.5 12",
            Self::Negative => "O 12 12 8.5 M 7.5 12 16.5 12",
            Self::Metal => "O 12 12 8.5 M A 12 12 5.4 190 255 M A 12 12 5.4 10 75",
            Self::AlphaRays => {
                "D 5 9 2.8 D 9 7 2.8 D 7 12 2.8 D 10.5 10.5 2.8 M 13 13 20 20 M 14.5 20 20 20 20 14.5"
            }
            Self::BetaRays => "D 6 6 2.6 M 9 7.5 12 7.5 10.5 12.5 16 12 14.5 17 20 20 M 15 21 20 20 19 15",
            Self::GammaRays => {
                "D 4.5 5 2.6 M 8 7 A 9.8 10.2 2.6 -90 90 M A 12.6 13.2 2.4 90 -90 M A 15 15 2.4 -60 90 M 16 17.5 20.5 20.5 M 15.5 21 20.5 20.5 20.5 15.5"
            }
            Self::Neutron => "D 16 12 5 M 2 9 8 9 M 4 12 8.5 12 M 2 15 8 15",
            Self::Sheet => "M 10.5 2.5 13.5 2.5 13.5 21.5 10.5 21.5 F M 2 12 7 12 M 4.5 9.5 7 12 4.5 14.5",
            Self::Magnet => {
                "M 5 4 5 12.5 A 12 12.5 7 180 0 19 4 14.5 4 14.5 12.5 A 12 12.5 2.5 0 180 9.5 4 Z M 5 8 9.5 8 M 14.5 8 19 8"
            }
            Self::Coil => "O 7.5 12 5 O 12 12 5 O 16.5 12 5",
            Self::Electromagnet => "O 7.5 15 5 O 12 15 5 O 16.5 15 5 M 5 4.5 19 4.5 M 16 1.5 19 4.5 16 7.5",
            Self::Wire => {
                "M 12 21 12 3 M 8.5 6.5 12 3 15.5 6.5 M A 12 9 9 150 30 M 16.8 12 19.8 13.5 19.2 17"
            }
            Self::Bubble => {
                "M A 12 12 8.5 0 40 M A 12 12 8.5 60 100 M A 12 12 8.5 120 160 M A 12 12 8.5 180 220 M A 12 12 8.5 240 280 M A 12 12 8.5 300 340"
            }
            Self::ElectricLines => "D 5 12 2.6 M 8.5 12 21 12 M 8 10 18.5 4 M 8 14 18.5 20",
            Self::MagneticLines => "D 12 12 1.2 O 12 12 4.6 O 12 12 9",
            Self::Person => "D 12 7 4 M 4.5 21 A 12 20.5 7.5 180 360 19.5 21 F",
            Self::Ambulance => {
                "M 1.5 6.5 14.5 6.5 14.5 17.5 1.5 17.5 F M 14.5 9.5 19 9.5 22.5 13.5 22.5 17.5 14.5 17.5 F D 6 18 2.4 D 18 18 2.4 M 8 9 8 15 M 5 12 11 12 M 7 4 10 4"
            }
            Self::Compass => "O 12 12 9 M 12 5 14.5 12 9.5 12 F M 9.5 12 14.5 12 12 19 Z",
            Self::Phone => "M 7 2.5 17 2.5 17 21.5 7 21.5 Z M 10.5 18.8 13.5 18.8 M 7 16.5 17 16.5",
            Self::Bulb => {
                "M A 12 9.5 6.5 120 420 M 9 15.5 9 18 15 18 15 15.5 M 10 21 14 21 M 10 10 12 12 14 10"
            }
            Self::Boat => "M 2 12 22 12 18 19 6 19 F M 12 12 12 3 18 9 12 9",
            Self::Map => "M 4 4 20 4 20 20 4 20 Z M 4 12 A 4 20 8 -90 0 M 4 7 A 4 20 13 -90 0",
            Self::Laser => "M 2.5 9 12 9 12 15 2.5 15 F M 12 12 22 12",
            Self::Around => {
                "M A 12 12 9 -35 35 M A 12 12 9 55 125 M A 12 12 9 145 215 M A 12 12 9 235 305 O 12 12 3.5"
            }
            Self::Strobe => "M 13 2.5 5 13.5 11 13.5 10 21.5 19 9.5 12.5 9.5 Z",
            Self::Lamp => "D 6 12 3 M 10.5 12 21.5 12 M 10 9.5 20 4 M 10 14.5 20 20",
            Self::Beams => "M 3 4 3 20 M 6.5 6 21 6 M 6.5 12 21 12 M 6.5 18 21 18",
            Self::Prism => "M 12 4 21 19 3 19 Z M 1 14 7 12 M 17 12 23 14.5 M 16.5 11 23 12",
            Self::HalfDisc => "M 9 3.5 A 9 12 8.5 -90 90 Z",
            Self::Lens => "M A 4.5 12 11.5 -48 48 A 19.5 12 11.5 132 228 Z",
            Self::Mirror => "M 13 3 13 21 M 13 4.5 17 7 M 13 9.5 17 12 M 13 14.5 17 17",
            Self::HollowMirror => "M A 5 12 11 -55 55 M 15.5 7.5 20 8.5 M 16 12 20.5 12 M 15.5 16.5 20 15.5",
            Self::Card => "M 10 3 14 3 14 21 10 21 F",
            Self::Across => "O 12 12 8.5 D 12 12 2.6",
            Self::Along => "M 12 3 12 21 M 8.5 6.5 12 3 15.5 6.5 M 8.5 17.5 12 21 15.5 17.5",
            Self::Mixed => "M 12 3 12 21 M 3 12 21 12 M 5.6 5.6 18.4 18.4 M 18.4 5.6 5.6 18.4",
            Self::Filter => "O 12 12 8.5 M 8 5 8 19 M 12 3.5 12 20.5 M 16 5 16 19",
            Self::Slits => "M 12 2.5 12 7 M 12 10 12 14 M 12 17 12 21.5",
            Self::SlitWidth => "M 12 2.5 12 7.5 M 12 16.5 12 21.5 M 7 7.5 17 7.5 M 7 16.5 17 16.5",
            Self::SlitGap => "M 6 5 6 19 M 18 5 18 19 M 6 12 18 12 M 9 9 6 12 9 15 M 15 9 18 12 15 15",
            Self::Wavelength => "M A 7 12 4 180 360 A 15 12 4 180 0 M 3 19 11 19",
            Self::Telescope => "M 3 14 17 6.5 19.5 11 5 18 Z M 11.5 15 8 21.5 M 11.5 15 16 21.5",
            Self::Block => "M 3 8 12 4 21 8 12 12 F M 3 8 12 12 12 21 3 17 F M 12 12 21 8 21 17 12 21 F",
            Self::Can => {
                "M 5.5 6 5.5 18 8 19.8 12 20.5 16 19.8 18.5 18 18.5 6 F \
                 M 5.5 6 8 4.2 12 3.5 16 4.2 18.5 6 16 7.8 12 8.5 8 7.8 F"
            }
            Self::Top => "M 4 8 20 8 12 21 F M 12 8 12 3",
            Self::Ramp => "M 2.5 18.5 21.5 6.5 21.5 18.5 F",
            Self::Domino => {
                "M 7 2.5 17 2.5 17 21.5 7 21.5 Z M 7 12 17 12 D 12 7.2 1.3 D 9.8 15 1.1 D 14.2 18.5 1.1"
            }
            Self::Resize => "M 5 19 19 5 M 12 5 19 5 19 12 M 12 19 5 19 5 12",
            Self::Spin => {
                "M 12 22 12 2.5 M 8.8 5.7 12 2.5 15.2 5.7 \
                 M 9 11 5 12.2 3 14 5 16.3 9.5 17.6 14.5 17.6 19 16.3 21 14 19 12.2 15.5 11 M 19 8.8 15.5 11 17.6 14.6"
            }
            Self::Press => "M 3 14 21 14 M 12 22 12 15 M 9 18 12 15 15 18 M 12 3 12 13 M 9 10 12 13 15 10",
            Self::Scenes => {
                "M 3.5 4 10.5 4 10.5 10.5 3.5 10.5 Z M 13.5 4 20.5 4 20.5 10.5 13.5 10.5 Z \
                 M 3.5 13.5 10.5 13.5 10.5 20 3.5 20 Z M 13.5 13.5 20.5 13.5 20.5 20 13.5 20 Z"
            }
            Self::Hill => "M 2 19 7 19 7 6 17 6 17 19 22 19",
            Self::Clock => "O 12 12 9 M 12 6.5 12 12 16 14.5",
            Self::Pit => "M 2 6 7 6 7 19 17 19 17 6 22 6",
            Self::Hump => "M 2 19 6 18.5 8.5 15 10.5 8.5 12 6.5 13.5 8.5 15.5 15 18 18.5 22 19",
            Self::Bowl => "M 3 5 5 12 8 17 12 19 16 17 19 12 21 5",
            Self::Spread => {
                "M 2 18 7 17 9.5 13 12 5 14.5 13 17 17 22 18 M 6 21.5 18 21.5 M 8 19.8 6 21.5 8 23 M 16 19.8 18 21.5 16 23"
            }
            Self::Camera => "M 3 7 8 7 9.5 4.5 14.5 4.5 16 7 21 7 21 19 3 19 Z O 12 13 3.6",
            Self::HalfMirror => {
                "M 5 19 19 5 M 1.5 12 22 12 M 12 12 12 2 M 19 9.5 22 12 19 14.5 M 9.5 4.5 12 2 14.5 4.5"
            }
            Self::Rough => "M 6 3 13 3 16 6 12.5 9 17 12 13.5 15 16 18 13 21 6 21 Z",
            Self::Dust => {
                "D 6 7 1.4 D 12 4.5 1.4 D 17.5 8 1.4 D 9 12 1.4 D 15 13 1.4 D 20 16 1.4 D 5.5 17 1.4 D 12 19 1.4"
            }
            Self::Planet => "D 12 12 8.5 M A 12 5.5 7 40 140 M A 12 18.5 7 -140 -40",
            Self::Ringed => "D 12 12 6 M 7 15.5 3 18.5 2 17 7 11 M 17 8.5 21 5.5 22 7 17 13 7 17.5",
            Self::Star => {
                "D 12 12 5 M 12 1.5 12 4 M 12 20 12 22.5 M 1.5 12 4 12 M 20 12 22.5 12 \
                 M 4.6 4.6 6.4 6.4 M 17.6 17.6 19.4 19.4 M 4.6 19.4 6.4 17.6 M 17.6 6.4 19.4 4.6"
            }
            Self::Dead => "M 5 2 12 12 9 1.5 M 19 22 12 12 15 22.5 D 12 12 4",
            Self::Rock => {
                "M 7 5 14 3.5 20 8 21 14.5 15.5 20 7.5 19.5 3 13 F M 9 10 11.5 9 M 14.5 14.5 17 13.5"
            }
            Self::Hole => "O 12 12 4.5 O 12 12 5.5 O 12 12 3.2 O 12 12 1.6 M A 12 12 9.5 150 390",
            Self::Effects => {
                "M 2.5 7 13 7 M 20 7 21.5 7 D 16.5 7 3.2 M 2.5 17 4 17 M 10.5 17 21.5 17 D 7.2 17 3.2"
            }
            Self::Angle => "M 20 19 4 19 16 6 M A 4 19 9 -45 0",
        }
    }

    /// Paint into the middle of `rect`. `fill` is for solid parts.
    pub fn paint(self, painter: &egui::Painter, rect: Rect, ink: Color32, fill: Color32) {
        let side = rect.width().min(rect.height());
        let from = rect.center() - Vec2::splat(side / 2.0);
        let at = |x: f32, y: f32| from + Vec2::new(x, y) * (side / 24.0);
        let stroke = Stroke::new((side / 13.0).max(1.4), ink);
        let mut line: Vec<Pos2> = vec![];
        let finish = |line: &mut Vec<Pos2>| {
            if line.len() > 1 {
                painter.add(Shape::line(std::mem::take(line), stroke));
            }
            line.clear();
        };
        let mut words = self.drawing().split_whitespace().peekable();
        while let Some(word) = words.next() {
            let mut next = || words.next().and_then(|w| w.parse::<f32>().ok()).expect("a number");
            match word {
                "M" => finish(&mut line),
                "Z" => {
                    painter.add(Shape::closed_line(std::mem::take(&mut line), stroke));
                }
                "F" => {
                    painter.add(Shape::convex_polygon(std::mem::take(&mut line), fill, stroke));
                }
                "O" | "D" => {
                    let (c, r) = (at(next(), next()), next() * side / 24.0);
                    painter.circle(c, r, if word == "D" { fill } else { Color32::TRANSPARENT }, stroke);
                }
                "A" => {
                    let (x, y, r, from, to) = (next(), next(), next(), next(), next());
                    for i in 0..=14u8 {
                        let a = (from + (to - from) * f32::from(i) / 14.0).to_radians();
                        let way = egui::emath::Rot2::from_angle(a) * Vec2::X;
                        line.push(at(x + way.x * r, y + way.y * r));
                    }
                }
                x => line.push(at(x.parse().expect("a number"), next())),
            }
        }
        finish(&mut line);
    }
}

/// A flat button with only an icon. `hint` says what it does.
pub fn button(ui: &mut Ui, icon: Icon, hint: &str) -> Response {
    button_in(ui, icon, hint, theme::INK, true)
}

pub fn button_in(ui: &mut Ui, icon: Icon, hint: &str, ink: Color32, enabled: bool) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(32.0), sense);
    let named = || egui::WidgetInfo::labeled(egui::Role::Button, enabled, hint);
    response.widget_info(named);
    if enabled && (response.hovered() || response.has_focus()) {
        ui.painter().rect_filled(rect, 8.0, ink.gamma_multiply(0.1));
    }
    let ink = if enabled { ink } else { ink.gamma_multiply(0.3) };
    icon.paint(ui.painter(), rect.shrink(6.5), ink, ink);
    let response = if enabled { response.on_hover_cursor(CursorIcon::PointingHand) } else { response };
    response.on_hover_text(hint)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_drawing_can_be_read() {
        let ctx = egui::Context::default();
        let painter = ctx.debug_painter();
        for icon in [
            Icon::Menu,
            Icon::Eye,
            Icon::Undo,
            Icon::Redo,
            Icon::Arrows,
            Icon::Info,
            Icon::Close,
            Icon::Enlarge,
            Icon::Play,
            Icon::Pause,
            Icon::Back,
            Icon::Forward,
            Icon::Restart,
            Icon::Turn,
            Icon::Learn,
            Icon::Laws,
            Icon::Ask,
            Icon::Energy,
            Icon::Plots,
            Icon::Details,
            Icon::Copy,
            Icon::Bin,
            Icon::Ball,
            Icon::Box,
            Icon::Beam,
            Icon::Disc,
            Icon::Hoop,
            Icon::Triangle,
            Icon::Hexagon,
            Icon::Spring,
            Icon::String,
            Icon::Car,
            Icon::Truck,
            Icon::Rod,
            Icon::Pin,
            Icon::Wind,
            Icon::Speaker,
            Icon::Wall,
            Icon::Cold,
            Icon::Room,
            Icon::Fine,
            Icon::Frequency,
            Icon::HeldEnd,
            Icon::FreeEnd,
            Icon::OpenEnd,
            Icon::HandEnd,
            Icon::HeldRight,
            Icon::FreeRight,
            Icon::OpenRight,
            Icon::HandRight,
            Icon::Join,
            Icon::Flame,
            Icon::Ice,
            Icon::Copper,
            Icon::Glass,
            Icon::Wood,
            Icon::Lift,
            Icon::Wing,
            Icon::Positive,
            Icon::Negative,
            Icon::Metal,
            Icon::Magnet,
            Icon::Coil,
            Icon::Electromagnet,
            Icon::Wire,
            Icon::Bubble,
            Icon::ElectricLines,
            Icon::MagneticLines,
            Icon::Map,
            Icon::Person,
            Icon::Ambulance,
            Icon::Compass,
            Icon::Phone,
            Icon::Bulb,
            Icon::Boat,
            Icon::Laser,
            Icon::Lamp,
            Icon::Beams,
            Icon::Prism,
            Icon::HalfDisc,
            Icon::Lens,
            Icon::Mirror,
            Icon::HollowMirror,
            Icon::Card,
            Icon::Across,
            Icon::Along,
            Icon::Mixed,
            Icon::Filter,
            Icon::Slits,
            Icon::SlitWidth,
            Icon::SlitGap,
            Icon::Wavelength,
            Icon::Telescope,
            Icon::Block,
            Icon::Can,
            Icon::Top,
            Icon::Ramp,
            Icon::Domino,
            Icon::Resize,
            Icon::Spin,
            Icon::Press,
            Icon::Strobe,
            Icon::Around,
            Icon::Scenes,
            Icon::Hill,
            Icon::Pit,
            Icon::Clock,
            Icon::Hump,
            Icon::Bowl,
            Icon::Spread,
            Icon::Camera,
            Icon::Angle,
        ] {
            icon.paint(&painter, Rect::from_min_size(Pos2::ZERO, Vec2::splat(24.0)), theme::INK, theme::RED);
        }
    }
}
