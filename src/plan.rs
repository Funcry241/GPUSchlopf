use super::*;
use std::collections::HashMap;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Job {
    pub bus: u64,
    pub mib: u64,
    pub model: u64,
    pub headroom: u64,
    pub duration_ms: u64,
    pub interactive: bool,
}
impl Job {
    pub fn frame(self) -> Frame {
        [
            2,
            self.bus,
            self.mib,
            self.model,
            self.headroom,
            self.duration_ms,
            self.interactive as u64,
            0,
        ]
    }
}
#[derive(Default)]
pub struct Plan {
    waiting: Vec<(u64, Frame, u64)>,
    // Protokoll 4 schließt nach einer Absage die Verbindung. Nur die
    // betroffene Karte merkt sich den Platzbedarf bis zum nächsten Versuch.
    demand: HashMap<u64, u64>,
    batches: HashMap<u64, (u64, u32)>,
}
impl Plan {
    pub(crate) fn blocked(&mut self, bus: u64, t: u64) {
        self.demand.insert(bus, t.saturating_add(30_000));
    }
    pub(crate) fn served(&mut self, bus: u64) {
        self.demand.remove(&bus);
    }
    pub(crate) fn pressure(&self, bus: u64, t: u64) -> bool {
        self.demand.get(&bus).is_some_and(|&until| until >= t)
    }
    pub(crate) fn waiting_on(&self, bus: u64, t: u64, except: u64) -> bool {
        self.pressure(bus, t)
            || self
                .waiting
                .iter()
                .any(|&(id, f, end)| id != except && end >= t && (f[1] == 0 || f[1] == bus))
    }
    pub(crate) fn defer_model(&mut self, model: u64) {
        self.waiting.retain(|q| q.1[3] != model)
    }
    pub(crate) fn must_yield(&self, bus: u64, model: u64, t: u64) -> bool {
        let full = self
            .batches
            .get(&bus)
            .is_some_and(|b| b.0 == model && b.1 >= 16);
        self.waiting.iter().any(|(_, f, expiry)| {
            *expiry >= t && (f[1] == 0 || f[1] == bus) && f[3] != model && (full || f[6] == 1)
        })
    }
    pub fn cancel(&mut self, id: u64) {
        self.waiting.retain(|q| q.0 != id)
    }
    pub fn submit(&mut self, id: u64, f: Frame, t: u64) {
        self.waiting.retain(|q| q.2 >= t);
        if let Some(q) = self.waiting.iter_mut().find(|q| q.0 == id) {
            if q.1 == f {
                q.2 = t.saturating_add(30000);
                return;
            }
        }
        self.cancel(id);
        self.waiting.push((id, f, t.saturating_add(30000)));
    }
    pub fn grant(&mut self, id: u64, bus: u64, model: u64) {
        self.cancel(id);
        let b = self.batches.entry(bus).or_default();
        *b = if b.0 == model {
            (model, b.1.saturating_add(1))
        } else {
            (model, 1)
        }
    }
    /// Bei gleichem Rang gewinnt der früheste Eintrag. Der 17. Platz gehört einem anderen Modell, sofern möglich.
    pub fn first(&self, bus: u64, space: u64, loaded: &[u64]) -> Option<u64> {
        let (last, count) = self.batches.get(&bus).copied().unwrap_or_default();
        let mut rank = usize::MAX;
        let mut best = None;
        for &(id, f, _) in &self.waiting {
            if f[2] > space || (f[1] != 0 && f[1] != bus) {
                continue;
            }
            let cold = !loaded.contains(&f[3]);
            let r = if count >= 16 && f[3] != last {
                usize::from(!cold)
            } else {
                2 + 2 * usize::from(f[6] == 0) + usize::from(cold)
            };
            if r < rank {
                rank = r;
                best = Some(id);
                if r == 0 {
                    break;
                }
            }
        }
        best
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn interaktiv_und_buendel() {
        let mut p = Plan::default();
        for i in 1..=1000 {
            p.submit(i, [2, 0, 1, i, 1, 1, u64::from(i == 999), 0], 1)
        }
        assert_eq!(p.first(1, 1, &[1]), Some(999));
        for _ in 0..16 {
            p.grant(999, 1, 999)
        }
        assert_eq!(p.first(1, 1, &[1, 999]), Some(2));
        assert_eq!(p.first(1, 0, &[]), None);
        p.submit(2000, [2, 2, 1, 1, 1, 1, 0, 0], 30002);
        assert_eq!(p.first(1, 1, &[]), None);
        assert_eq!(p.first(2, 1, &[]), Some(2000));
    }
}
