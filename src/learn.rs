use std::collections::HashMap;
#[derive(Default)]
pub(crate) struct Times(HashMap<(u64, u64, u64), (u64, u32)>);
impl Times {
    pub fn record(&mut self, model: u64, bus: u64, count: u64, us: u64) {
        if !(1..=180_000_000).contains(&us) {
            return;
        }
        let e = self.0.entry((model, bus, count)).or_insert((us, 0));
        e.0 = (3 * e.0 + us) / 4;
        e.1 = e.1.saturating_add(1)
    }
    pub fn estimate(&self, model: u64, bus: u64, count: u64) -> Option<u64> {
        self.0
            .get(&(model, bus, count))
            .filter(|x| x.1 >= 3)
            .map(|x| x.0)
    }
}
#[test]
fn stapel_getrennt() {
    let mut t = Times::default();
    for _ in 0..3 {
        t.record(1, 2, 4, 1000)
    }
    t.record(1, 2, 4, 600);
    assert_eq!(t.estimate(1, 2, 4), Some(900));
    assert_eq!(t.estimate(1, 2, 1), None);
    assert_eq!(t.estimate(2, 2, 4), None);
}
