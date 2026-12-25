//! Molecules sorted into cells, so that each looks for others only nearby.

#[derive(Clone, Debug, Default)]
pub(crate) struct Cells {
    n: [usize; 3],
    width: [f64; 3],
    /// Where each cell begins in `order`.
    start: Vec<u32>,
    /// Molecule numbers, cell by cell.
    pub order: Vec<u32>,
    /// Positions in that order.
    pub at: Vec<[f64; 3]>,
    cell: Vec<u32>,
}

impl Cells {
    /// `reach` is the least width a cell may have.
    pub fn sort(&mut self, r: &[[i64; 3]], size: [f64; 3], dims: usize, reach: f64) {
        // About one molecule a cell is quickest.
        let volume: f64 = size[..dims].iter().product();
        let each = fs_core::math::pow(volume / r.len().max(1) as f64, 1.0 / dims as f64);
        let least = reach.max(each);
        for a in 0..3 {
            self.n[a] = if a < dims { ((size[a] / least) as usize).max(1) } else { 1 };
            self.width[a] = if a < dims { size[a] / self.n[a] as f64 } else { 1.0 };
        }
        let total = self.n[0] * self.n[1] * self.n[2];
        self.start.clear();
        self.start.resize(total + 1, 0);
        self.cell.clear();
        for q in r {
            let [x, y, z] = self.of(q.map(|v| v as f64));
            let c = (x * self.n[2] + z) * self.n[1] + y;
            self.cell.push(c as u32);
            self.start[c + 1] += 1;
        }
        for c in 0..total {
            self.start[c + 1] += self.start[c];
        }
        self.order.resize(r.len(), 0);
        self.at.resize(r.len(), [0.0; 3]);
        let mut next = self.start.clone();
        for (i, &c) in self.cell.iter().enumerate() {
            let slot = &mut next[c as usize];
            self.order[*slot as usize] = i as u32;
            self.at[*slot as usize] = r[i].map(|v| v as f64);
            *slot += 1;
        }
    }

    /// The cell of a point. Whatever is pressed into a wall counts as in the
    /// cell beside it.
    fn of(&self, r: [f64; 3]) -> [usize; 3] {
        std::array::from_fn(|a| ((r[a] / self.width[a]).max(0.0) as usize).min(self.n[a] - 1))
    }

    /// Visit the runs of `at` that may hold neighbours of a point.
    pub fn near(&self, r: [f64; 3], mut visit: impl FnMut(std::ops::Range<usize>)) {
        let c = self.of(r);
        let span = |a: usize| c[a].saturating_sub(1)..=(c[a] + 1).min(self.n[a] - 1);
        // Cells above each other are next to each other in `at`.
        let y = span(1);
        for x in span(0) {
            for z in span(2) {
                let row = (x * self.n[2] + z) * self.n[1];
                visit(self.start[row + y.start()] as usize..self.start[row + y.end() + 1] as usize);
            }
        }
    }
}
