//! Structural support graph, provided by `wiel_engine::physics::struts`.

pub use wiel_engine::physics::struts::{Struts, GONE, NEVER, ROOTED, THERE};

#[cfg(all(test, feature = "c-kernels"))]
mod tests {
    use super::*;
    use crate::game::dice::dice;
    use crate::game::models::town::{panels::panels, KINDS};
    use rand::Rng;

    #[test]
    fn town_panels_agree_between_c17_and_rust() {
        let mut rng = dice();
        for s in KINDS.iter().map(|k| &panels(*k).struts) {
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
