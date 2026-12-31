//! What holds what in a building, and which parts are left without anything under them when others break. The
//! search is written twice, here and in `csrc/phys/struct_graph.h`; `both_find_the_same` compares them.

/// States of a part: broken, there, and standing on the ground.
pub const GONE: u8 = 0;
pub const THERE: u8 = 1;
pub const ROOTED: u8 = 2;
/// Depth of a part that nothing holds.
pub const NEVER: u8 = 255;

#[derive(Default)]
pub struct Struts {
    /// Edges of each part in `to` and `cost`, up to those of the next one.
    first: Vec<u32>,
    to: Vec<u16>,
    /// 0 for what rests on the part and 1 for what hangs from its side.
    cost: Vec<u8>,
    /// How many parts away from something that rests on the ground each one can hang.
    pub limit: Vec<u8>,
    /// State of each part in the untouched building.
    pub feet: Vec<u8>,
}

impl Struts {
    /// `edges` go from what holds to what is held, with their cost.
    pub fn new(count: usize, edges: &[(u16, u16, u8)]) -> Self {
        let mut s = Self { first: vec![0; count + 1], to: vec![0; edges.len()], cost: vec![0; edges.len()], limit: vec![2; count], feet: vec![THERE; count] };
        for e in edges {
            s.first[e.0 as usize + 1] += 1;
        }
        for i in 0..count {
            s.first[i + 1] += s.first[i];
        }
        let mut at = s.first.clone();
        for &(from, to, cost) in edges {
            let k = &mut at[from as usize];
            (s.to[*k as usize], s.cost[*k as usize]) = (to, cost);
            *k += 1;
        }
        s
    }

    /// Adjacent structural panels in the CSR graph.
    pub fn neighbors(&self, i: usize) -> &[u16] {
        let a = self.first[i] as usize;
        let b = self.first[i + 1] as usize;
        &self.to[a..b]
    }

    /// Fills `depth` with how far each part hangs, or `NEVER`, and says how many are held.
    pub fn hold(&self, feet: &[u8], depth: &mut [u8]) -> usize {
        #[cfg(feature = "c-kernels")]
        return crate::game::kernels::hold(&self.first, &self.to, &self.cost, &self.limit, feet, depth);
        #[cfg(not(feature = "c-kernels"))]
        self.hold_rust(feet, depth)
    }

    pub fn hold_rust(&self, feet: &[u8], depth: &mut [u8]) -> usize {
        let (mut now, mut next, mut held) = (Vec::with_capacity(feet.len()), Vec::with_capacity(feet.len()), 0);
        for (i, f) in feet.iter().enumerate() {
            depth[i] = NEVER;
            if *f == ROOTED {
                depth[i] = 0;
                now.push(i);
            }
        }
        for d in 0..NEVER - 1 {
            // What rests on something is as deep as it, so the list grows while it is read. Each part enters it twice
            // at most: from the round before, and from this one.
            let mut k = 0;
            while k < now.len().min(2 * feet.len()) {
                let i = now[k];
                k += 1;
                if depth[i] != d {
                    continue;
                }
                held += 1;
                for e in self.first[i] as usize..self.first[i + 1] as usize {
                    let (j, far) = (self.to[e] as usize, d.saturating_add(self.cost[e]));
                    if feet[j] != GONE && far <= self.limit[j] && far < depth[j] {
                        depth[j] = far;
                        if far == d { now.push(j) } else { next.push(j) }
                    }
                }
            }
            now.clear();
            std::mem::swap(&mut now, &mut next);
            if now.is_empty() {
                break;
            }
        }
        held
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::dice::dice;
    use rand::Rng;

    /// Two posts of two parts with a beam of five on them.
    fn gate() -> Struts {
        let mut edges = vec![(0, 2, 0), (1, 3, 0), (2, 4, 0), (3, 8, 0)];
        edges.extend((4..8).flat_map(|i| [(i, i + 1, 1), (i + 1, i, 1)]));
        let mut s = Struts::new(9, &edges);
        s.feet[..2].fill(ROOTED);
        s
    }

    #[test]
    fn a_beam_falls_from_where_nothing_holds_it() {
        let s = gate();
        let mut depth = vec![0; 9];
        assert_eq!(s.hold(&s.feet, &mut depth), 9);
        assert_eq!(depth, [0, 0, 0, 0, 0, 1, 2, 1, 0]);
        let mut feet = s.feet.clone();
        feet[3] = GONE;
        assert_eq!(s.hold(&feet, &mut depth), 6);
        assert_eq!(depth, [0, 0, 0, NEVER, 0, 1, 2, NEVER, NEVER]);
        feet[0] = GONE;
        assert_eq!(s.hold(&feet, &mut depth), 1);
    }

    #[cfg(feature = "c-kernels")]
    #[test]
    fn both_find_the_same() {
        use crate::game::models::town::{panels::panels, KINDS};
        let mut rng = dice();
        let mut graphs: Vec<Struts> = Vec::new();
        for _ in 0..200 {
            let n = rng.gen_range(1..300u16);
            let edges: Vec<_> = (0..rng.gen_range(0..n as usize * 5)).map(|_| (rng.gen_range(0..n), rng.gen_range(0..n), rng.gen_range(0..2u8))).collect();
            let mut s = Struts::new(n as usize, &edges);
            s.feet.iter_mut().for_each(|f| *f = [THERE, THERE, THERE, ROOTED][rng.gen_range(0..4)]);
            s.limit.iter_mut().for_each(|l| *l = rng.gen_range(0..6));
            graphs.push(s);
        }
        for s in graphs.iter().chain(KINDS.iter().map(|k| &panels(*k).struts)) {
            for _ in 0..12 {
                let share = rng.gen_range(0.0..0.8);
                let feet: Vec<u8> = s.feet.iter().map(|f| if rng.gen_bool(share) { GONE } else { *f }).collect();
                let (mut a, mut b) = (vec![7; feet.len()], vec![9; feet.len()]);
                assert_eq!(s.hold(&feet, &mut a), s.hold_rust(&feet, &mut b));
                assert_eq!(a, b);
            }
        }
    }
}
