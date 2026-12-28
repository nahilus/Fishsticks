//! Someone somewhere, with a clock and three rulers at right angles. Speeds and
//! directions are always those that such an observer measures on the spot.

use crate::space::{Four, Hole, Space, product, through};
use fs_core::V3;

#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub space: Space,
    pub at: Four,
    /// Their own motion, dx/dτ, and then the three rulers.
    axes: [Four; 4],
    /// Which ways, on the map, the rulers point as nearly as they can.
    ways: [V3; 3],
}

impl Frame {
    /// One who does not move on the map. Within a hole nobody can do that, nor
    /// close to one that spins.
    pub fn hovering(space: Space, r: V3) -> Option<Self> {
        let at = [0.0, r.x, r.y, r.z];
        let slow = -space.metric(&at)[0][0];
        (slow > 1e-12).then(|| Self::moving(space, at, [1.0 / slow.sqrt(), 0.0, 0.0, 0.0]))
    }

    /// One who came straight in from rest, very far from a mass without a spin.
    /// This goes on inside the edge, where nobody can hover.
    pub fn falling(hole: Hole, r: V3) -> Self {
        let f = (hole.edge() / r.length()).sqrt();
        let p = r.normalize() * (-f / (1.0 + f));
        let at = [0.0, r.x, r.y, r.z];
        let space = Space::Hole(hole);
        Self::moving(space, at, space.flow(&at, &[-1.0, p.x, p.y, p.z]).0)
    }

    /// One who moves with dx/dτ = `u`, of any length that is not zero.
    pub fn moving(space: Space, at: Four, u: Four) -> Self {
        let g = space.metric(&at);
        let r = V3::new(at[1], at[2], at[3]);
        // Out, round, and up, so that round masses look round.
        let out = if space.round() { r.normalize_or(V3::X) } else { V3::X };
        let round = if out.z.abs() > 0.999 { V3::X } else { V3::Z.cross(out) };
        let up = out.cross(round).normalize();
        let ways = [out, up.cross(out), up];
        let size = (-product(&g, &u, &u)).sqrt();
        let mut axes = [u.map(|c| c / size); 4];
        for (i, w) in ways.iter().enumerate() {
            let mut a = [0.0, w.x, w.y, w.z];
            for (k, b) in axes.iter().enumerate().take(i + 1) {
                let part = product(&g, &a, b) * if k == 0 { -1.0 } else { 1.0 };
                for j in 0..4 {
                    a[j] -= part * b[j];
                }
            }
            let size = product(&g, &a, &a).sqrt();
            axes[i + 1] = a.map(|c| c / size);
        }
        Self { space, at, axes, ways }
    }

    fn blend(&self, time: f64, v: V3) -> Four {
        let parts = [time, v.dot(self.ways[0]), v.dot(self.ways[1]), v.dot(self.ways[2])];
        std::array::from_fn(|j| (0..4).map(|i| parts[i] * self.axes[i][j]).sum())
    }

    /// dx/dτ of something that this observer sees moving at `v`, in parts of c.
    pub fn thrown(&self, v: V3) -> Four {
        let gamma = 1.0 / (1.0 - v.length_squared()).sqrt();
        self.blend(gamma, v * gamma)
    }

    /// Light with energy 1 for this observer.
    pub fn flash(&self, way: V3) -> Four {
        self.blend(1.0, way.normalize())
    }

    /// One who passes here at `v`, in parts of c.
    pub fn boosted(&self, v: V3) -> Self {
        Self::moving(self.space, self.at, self.thrown(v))
    }

    /// Their own motion, dx/dτ.
    pub fn u(&self) -> Four {
        self.axes[0]
    }

    /// The momentum that goes with a motion.
    pub fn momentum(&self, u: &Four) -> Four {
        through(&self.space.metric(&self.at), u)
    }

    /// Energy and velocity (in parts of c) of what has momentum `p`, as measured
    /// here.
    pub fn measure(&self, p: &Four) -> (f64, V3) {
        let part = |i: usize| (0..4).map(|j| self.axes[i][j] * p[j]).sum::<f64>();
        let energy = -part(0);
        let v = self.ways[0] * part(1) + self.ways[1] * part(2) + self.ways[2] * part(3);
        (energy, v / energy)
    }
}
