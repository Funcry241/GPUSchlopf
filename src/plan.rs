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
#[derive(Clone, Copy)]
struct Bedarf {
    bus: u64,
    kennung: [u64; 2],
    ab: u64,
    bis: u64,
}
#[derive(Default)]
struct Karte {
    zuletzt: u64,
    folge: u32,
    zusagen: u64,
    wechsel: u64,
    messungen: u64,
    summe: u64,
    zusatz_ms: u64,
}
#[derive(Default)]
pub struct Plan {
    waiting: Vec<(u64, Frame, u64)>,
    // Protokoll 4 schließt nach einer Absage die Verbindung. Nur die
    // betroffene Karte merkt sich den Platzbedarf bis zum nächsten Versuch.
    demand: Vec<Bedarf>,
    batches: HashMap<u64, Karte>,
}
impl Plan {
    pub(crate) fn blocked(&mut self, bus: u64, kennung: [u64; 2], t: u64, erneut: u64) {
        self.demand.retain(|d| d.bis >= t);
        let (ab, bis) = if erneut != 0 {
            // Während der Client schläft, darf ein anderes Modell weiterarbeiten.
            let faellig = t.saturating_add(erneut);
            (
                faellig.saturating_sub(20_000).max(t),
                faellig.saturating_add(5_000),
            )
        } else {
            (
                t,
                t.saturating_add(if kennung[0] != 0 { 65_000 } else { 30_000 }),
            )
        };
        if let Some(d) = self.demand.iter_mut().find(|d| d.kennung == kennung) {
            d.ab = ab;
            d.bis = bis;
            d.bus = bus;
        } else if self.demand.len() < 1024 {
            self.demand.push(Bedarf {
                bus,
                kennung,
                ab,
                bis,
            });
        }
    }
    pub(crate) fn served(&mut self, kennung: [u64; 2]) {
        self.demand.retain(|d| d.kennung != kennung);
    }
    pub(crate) fn first_place(&self, bus: u64, t: u64) -> Option<[u64; 2]> {
        self.demand
            .iter()
            .find(|d| d.bus == bus && d.ab <= t && d.bis >= t)
            .map(|d| d.kennung)
    }
    pub(crate) fn pressure(&self, bus: u64, t: u64) -> bool {
        self.first_place(bus, t).is_some()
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
            .is_some_and(|b| b.zuletzt == model && b.folge >= 16);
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
        b.zusagen = b.zusagen.saturating_add(1);
        if b.zuletzt == model {
            b.folge = b.folge.saturating_add(1);
        } else {
            if b.zuletzt != 0 {
                b.wechsel = b.wechsel.saturating_add(1);
            }
            b.zuletzt = model;
            b.folge = 1;
        }
    }
    pub(crate) fn zusatz(&mut self, bus: u64, ms: u64) {
        let b = self.batches.entry(bus).or_default();
        b.zusatz_ms = b.zusatz_ms.saturating_add(ms);
    }
    pub(crate) fn messen(&mut self, cards: &[Card]) {
        for c in cards {
            if c.bus != 0 && c.load <= 100 {
                let b = self.batches.entry(c.bus).or_default();
                b.messungen = b.messungen.saturating_add(1);
                b.summe = b.summe.saturating_add(c.load);
            }
        }
    }
    pub(crate) fn bilanz(&self, bus: u64) -> Frame {
        let Some(b) = self.batches.get(&bus) else {
            return [0, bus, 0, 0, 0, 0, 0, 0];
        };
        [
            0,
            bus,
            b.zusagen,
            b.wechsel,
            b.messungen,
            b.summe,
            b.zusatz_ms,
            0,
        ]
    }
    /// Bei gleichem Rang gewinnt der früheste Eintrag. Der 17. Platz gehört einem anderen Modell, sofern möglich.
    pub fn first(&self, bus: u64, space: u64, loaded: &[u64]) -> Option<u64> {
        let (last, count) = self
            .batches
            .get(&bus)
            .map(|k| (k.zuletzt, k.folge))
            .unwrap_or_default();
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

#[test]
fn kartenbilanz_ohne_erfundene_nullwerte() {
    let mut p = Plan::default();
    for last in [101, 0, 60] {
        p.messen(&[Card {
            bus: 1,
            load: last,
            ..Default::default()
        }]);
    }
    for m in [17, 17, 18] {
        p.grant(1, 1, m);
    }
    p.grant(1, 2, 19);
    p.zusatz(1, 20000);
    assert_eq!(p.bilanz(1), [0, 1, 3, 1, 2, 60, 20000, 0]);
    assert_eq!(p.bilanz(2), [0, 2, 1, 0, 0, 0, 0, 0]);
}

#[test]
fn spaete_anfrage_haelt_karte_nicht_fuenf_minuten_frei() {
    let mut p = Plan::default();
    p.blocked(1, [42, 2], 100, 300_000);
    assert!(!p.pressure(1, 280_099));
    assert!(p.pressure(1, 280_100));
    assert!(p.pressure(1, 305_100));
    assert!(!p.pressure(1, 305_101));
}
