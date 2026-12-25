//! Protokoll 4: Speicher für einen getrennten Modellprozess, Rechenzeit je Schritt.
//! Frei wird ein Platz durch das geprüfte Ende dieses Prozesses, nie durch einen Messwert.
use super::*;
use crate::prozess;

#[derive(Clone, Copy, Default)]
pub(super) struct Platz {
    bus: u64,
    mib: u64,
    pid: u32,
    start: u64,
    /// Modell des offenen Rechenfensters, 0 ohne Fenster.
    modell: u64,
    seit: u64,
    /// Beginn nach der Systemuhr. Nur um Rechnen während eines Dienstausfalls zu zählen.
    uhr: u64,
    getrennt: bool,
}
impl Platz {
    pub(super) fn rechnet(&self, modell: u64) -> bool {
        self.modell == modell
    }
    fn lebt(&self) -> bool {
        self.pid != 0 && prozess::lebt(self.pid, self.start)
    }
}
const FALSCH: Frame = [1, 0, 0, 0, 0, 0, 0, 0];
const BELEGT: Frame = [2, 0, 0, 0, 0, 0, 0, 0];
const VORRANG: Frame = [4, 0, 0, 0, 0, 0, 0, 0];

pub(super) fn laden(dir: &Path) -> io::Result<HashMap<u64, Platz>> {
    let mut plaetze = HashMap::new();
    for f in fs::read_dir(dir)? {
        let f = f?;
        let name = f.file_name();
        let Some(id) = name
            .to_string_lossy()
            .strip_prefix("platz-")
            .map(str::parse)
        else {
            continue;
        };
        let v: Vec<u64> = fs::read_to_string(f.path())?
            .split_whitespace()
            .map_while(|w| w.parse().ok())
            .collect();
        let [bus, mib, pid, start, modell, seit, uhr] = v[..] else {
            // Umbenennen ist gegen Prozessabstürze sicher. Halbe Dateien entstehen nur
            // bei Stromausfall, und den überlebt auch der Modellprozess nicht.
            fs::remove_file(f.path())?;
            continue;
        };
        let platz = Platz {
            bus,
            mib,
            pid: pid.try_into().map_err(io::Error::other)?,
            start,
            modell,
            seit,
            uhr,
            getrennt: true,
        };
        plaetze.insert(id.map_err(io::Error::other)?, platz);
    }
    Ok(plaetze)
}

impl Ledger {
    fn platz_sichern(&self, id: u64, p: Platz) -> io::Result<()> {
        let neu = self.dir.join(format!("neu-{id}"));
        let mut f = File::create(&neu)?;
        writeln!(
            f,
            "{} {} {} {} {} {} {}",
            p.bus, p.mib, p.pid, p.start, p.modell, p.seit, p.uhr
        )?;
        drop(f);
        fs::rename(neu, self.dir.join(format!("platz-{id}")))
    }
    fn platz_entfernen(&mut self, id: u64) -> io::Result<()> {
        self.plaetze.remove(&id);
        match fs::remove_file(self.dir.join(format!("platz-{id}"))) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }
    /// Schließt ein offenes Fenster und berechnet die tatsächliche Dauer, auch Überziehen.
    fn fenster_zu(&mut self, p: &mut Platz, stamp: u64) -> io::Result<u64> {
        if p.modell == 0 {
            return Ok(0);
        }
        let ende = stamp.max(p.seit + 1);
        self.budget.close(p.modell, p.seit, ende)?;
        p.modell = 0;
        Ok(ende - p.seit)
    }
    /// Ein offenes Fenster sperrt sein Modell auch nach Ablauf der Zusage.
    pub(super) fn rechnet(&self, modell: u64) -> bool {
        self.plaetze.values().any(|p| p.rechnet(modell))
    }
    /// Lief beim Neustart noch ein Fenster, zählt die Zeit seit seinem Beginn weiter.
    pub(super) fn platz_nachholen(mut self) -> io::Result<Self> {
        for p in self.plaetze.values().filter(|p| p.modell != 0) {
            let ende = p.seit.saturating_add(now().saturating_sub(p.uhr));
            self.budget.stop(p.modell, ende)?;
            self.budget.origin = self.budget.origin.max(ende);
        }
        Ok(self)
    }
    pub(super) fn platz_mib(&self, bus: u64) -> u64 {
        self.plaetze
            .values()
            .filter(|p| p.bus == bus)
            .fold(0, |s, p| s.saturating_add(p.mib))
    }
    /// Prozesse, deren Ende der Dienst nach einem Neustart abwarten muss.
    pub fn besitzer(&self) -> Vec<(u64, u32, u64)> {
        self.plaetze
            .iter()
            .filter(|(_, p)| p.pid != 0)
            .map(|(&id, p)| (id, p.pid, p.start))
            .collect()
    }
    pub(super) fn platz_abgleichen(&mut self, stamp: u64) -> io::Result<()> {
        let ids: Vec<_> = self.plaetze.keys().copied().collect();
        for id in ids {
            self.beendet(id, stamp)?;
        }
        Ok(())
    }
    fn beendet(&mut self, id: u64, stamp: u64) -> io::Result<()> {
        let Some(mut p) = self.plaetze.get(&id).copied() else {
            return Ok(());
        };
        if p.pid == 0 || p.lebt() {
            return Ok(());
        }
        self.fenster_zu(&mut p, stamp)?;
        self.platz_entfernen(id)?;
        if !p.getrennt {
            // Der verbundene Client darf einen Ersatzprozess melden.
            p.pid = 0;
            self.plaetze.insert(id, p);
        }
        Ok(())
    }
    pub(super) fn platz(
        &mut self,
        id: u64,
        f: Frame,
        cards: &[Card],
        stamp: u64,
    ) -> io::Result<Frame> {
        if f[0] == 10 {
            return Ok(self.platz_suchen(id, f, cards, stamp));
        }
        if f[0] == 14 {
            self.beendet(id, stamp)?;
            return Ok([0; 8]);
        }
        let Some(mut p) = self.plaetze.get(&id).copied() else {
            return Ok(FALSCH);
        };
        let mut antwort = [0; 8];
        match f[0] {
            0 if p.pid == 0 => {
                self.platz_entfernen(id)?;
                return Ok(antwort);
            }
            0 => {
                p.getrennt = true;
                self.plaetze.insert(id, p);
                return Ok(antwort);
            }
            11 => {
                let Ok(pid) = u32::try_from(f[1]) else {
                    return Ok(FALSCH);
                };
                if p.modell != 0 || p.lebt() {
                    return Ok(FALSCH);
                }
                let Ok(Some(start)) = prozess::start(pid) else {
                    return Ok(FALSCH);
                };
                (p.pid, p.start) = (pid, start);
                antwort[1] = start;
            }
            12 => {
                let [_, modell, wunsch, mindest, ..] = f;
                if modell == 0 || mindest == 0 || mindest > wunsch.min(budget::LIMIT) {
                    return Ok(FALSCH);
                }
                if p.modell != 0 || !p.lebt() {
                    return Ok(FALSCH);
                }
                // Ein nur bereitgehaltenes Modell rechnet nicht und sperrt niemanden.
                let mut alt = self.items.values();
                if self.rechnet(modell) || alt.any(|l| l.model == modell && l.state != State::Warm)
                {
                    return Ok(BELEGT);
                }
                if self.plan.must_yield(p.bus, modell, stamp) {
                    return Ok(VORRANG);
                }
                let zeit = self.budget.rest(modell, stamp, wunsch);
                if zeit < mindest {
                    let warten = self.budget.warten(modell, stamp, mindest);
                    return Ok([3, warten, 0, 0, 0, 0, 0, 0]);
                }
                // Erst das volle Fenster buchen, dann rechnen. Ein Absturz
                // dazwischen kostet Rechenzeit, schenkt aber keine.
                antwort[2] = self.budget.charge(modell, stamp, zeit)?;
                antwort[1] = zeit;
                (p.modell, p.seit, p.uhr) = (modell, stamp, now());
            }
            13 if p.modell != 0 => antwort[1] = self.fenster_zu(&mut p, stamp)?,
            _ => return Ok(FALSCH),
        }
        self.platz_sichern(id, p)?;
        self.plaetze.insert(id, p);
        Ok(antwort)
    }
    fn platz_suchen(&mut self, id: u64, f: Frame, cards: &[Card], stamp: u64) -> Frame {
        let wunsch = &f[2..5];
        if self.plaetze.contains_key(&id) || wunsch.iter().all(|&m| m == 0) {
            return FALSCH;
        }
        let mut vorrang = false;
        for (wahl, &mib) in wunsch.iter().enumerate().filter(|w| *w.1 != 0) {
            let karte = cards
                .iter()
                .filter(|c| c.bus != 0 && c.uuid != 0 && (f[1] == 0 || c.bus == f[1]))
                .filter(|c| {
                    let reserve = if c.display { 1024 } else { 256 };
                    c.free.saturating_sub(self.pending(c.bus)) >= mib.saturating_add(reserve)
                })
                .filter(|c| {
                    let weicht = self.plan.must_yield(c.bus, 0, stamp);
                    vorrang |= weicht;
                    !weicht
                })
                .min_by_key(|c| (c.display, c.load, std::cmp::Reverse(c.free)));
            if let Some(c) = karte {
                // Ohne gemeldeten Prozess gibt es keine Rechenzeit. Deshalb genügt
                // bis dahin das Buch im Speicher, eine Datei entsteht erst mit ihm.
                self.plaetze.insert(
                    id,
                    Platz {
                        bus: c.bus,
                        mib,
                        ..Default::default()
                    },
                );
                let (hoch, tief) = ((c.uuid >> 64) as u64, c.uuid as u64);
                return [0, c.bus, mib, wahl as u64, hoch, tief, c.free, 0];
            }
        }
        if vorrang {
            VORRANG
        } else {
            BELEGT
        }
    }
}
#[cfg(test)]
mod tests;
