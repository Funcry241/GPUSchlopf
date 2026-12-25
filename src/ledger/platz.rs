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
    angemeldet: u64,
    halten_bis: Option<u64>,
}
impl Platz {
    pub(super) fn rechnet(&self, modell: u64) -> bool {
        self.modell == modell
    }
    pub(super) fn bus(&self) -> u64 {
        self.bus
    }
    fn lebt(&self) -> bool {
        self.pid != 0 && prozess::lebt(self.pid, self.start)
    }
}
fn ablehnung(grund: u64) -> Frame {
    [grund, 0, 0, 0, 0, 0, 0, 0]
}
const FALSCH: Frame = [1, 0, 0, 0, 0, 0, 0, 0];
const BELEGT: Frame = [2, 0, 0, 0, 0, 0, 0, 0];
const VORRANG: Frame = [4, 0, 0, 0, 0, 0, 0, 0];

// Ein Datensatz entspricht genau einem Prozesszustand. Beim Start
// bleiben von jeder ID nur der letzte Zustand oder die Löschung übrig.
fn schreiben(f: &mut File, id: u64, p: Platz) -> io::Result<()> {
    Ledger::append(
        f,
        [
            id,
            p.bus,
            p.mib,
            u64::from(p.pid),
            p.start,
            p.modell,
            p.seit,
            p.uhr,
        ],
    )
}
pub(super) fn laden(dir: &Path) -> io::Result<HashMap<u64, Platz>> {
    let mut plaetze = HashMap::new();
    // Bestehende Einträge aus dem ersten Protokoll-4-Entwurf übernehmen.
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(key) = name.to_str().and_then(|n| n.strip_prefix("platz-")) else {
            continue;
        };
        let id = key.parse().map_err(io::Error::other)?;
        let text = fs::read_to_string(entry.path())?;
        let fields = text
            .split_whitespace()
            .map(str::parse::<u64>)
            .collect::<Result<Vec<_>, _>>()
            .map_err(io::Error::other)?;
        let [bus, mib, pid, start, modell, seit, uhr] = fields[..] else {
            return Err(io::Error::other("Unvollständiger Platz"));
        };
        plaetze.insert(
            id,
            Platz {
                bus,
                mib,
                pid: pid.try_into().map_err(io::Error::other)?,
                start,
                modell,
                seit,
                uhr,
                getrennt: true,
                ..Default::default()
            },
        );
    }
    let path = dir.join("platzbuch");
    if path.try_exists()? {
        let data = fs::read(path)?;
        // Erst nach vollständigem Schreiben geht die Antwort an den Client.
        for row in data.as_chunks::<64>().0 {
            let [id, bus, mib, pid, start, modell, seit, uhr] = std::array::from_fn(|i| {
                u64::from_le_bytes(row[i * 8..i * 8 + 8].try_into().unwrap())
            });
            if id == 0 {
                return Err(io::Error::other("Ungültige Platzkennung"));
            }
            if [bus, mib, pid, start, modell, seit, uhr] == [0; 7] {
                plaetze.remove(&id);
                continue;
            }
            if bus == 0 || mib == 0 || pid == 0 {
                return Err(io::Error::other("Platzbuch beschädigt"));
            }
            plaetze.insert(
                id,
                Platz {
                    bus,
                    mib,
                    pid: pid.try_into().map_err(io::Error::other)?,
                    start,
                    modell,
                    seit,
                    uhr,
                    getrennt: true,
                    ..Default::default()
                },
            );
        }
    }
    Ok(plaetze)
}
pub(super) fn journal(dir: &Path, plaetze: &HashMap<u64, Platz>) -> io::Result<File> {
    let path = dir.join("platzbuch");
    let tmp = dir.join("platzbuch.neu");
    let mut file = File::create(&tmp)?;
    for (&id, &p) in plaetze {
        schreiben(&mut file, id, p)?;
    }
    file.sync_data()?;
    drop(file);
    fs::rename(tmp, &path)?;
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry
            .file_name()
            .to_string_lossy()
            .strip_prefix("platz-")
            .is_some_and(|s| s.parse::<u64>().is_ok())
        {
            fs::remove_file(entry.path())?;
        }
    }
    File::options().append(true).open(path)
}
impl Ledger {
    fn platz_sichern(&mut self, id: u64, p: Platz) -> io::Result<()> {
        schreiben(&mut self.platzbuch, id, p)
    }
    fn platz_entfernen(&mut self, id: u64) -> io::Result<()> {
        if self.plaetze.get(&id).is_some_and(|p| p.pid != 0) {
            schreiben(&mut self.platzbuch, id, Platz::default())?;
            let p = self.plaetze[&id];
            boot::entfernen(&self.dir, id, p.pid, p.start);
        }
        self.plaetze.remove(&id);
        self.baeume.remove(&id);
        Ok(())
    }
    /// Schließt ein offenes Fenster und berechnet die tatsächliche Dauer, auch Überziehen.
    fn fenster_zu(&mut self, p: &mut Platz, stamp: u64) -> io::Result<u64> {
        if p.modell == 0 {
            return Ok(0);
        }
        let ende = stamp.max(p.seit.saturating_add(1));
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
        for (&id, p) in &self.plaetze {
            if let Ok(job) = baum::Baum::wieder(p.pid, p.start) {
                self.baeume.insert(id, std::sync::Arc::new(job));
            }
        }
        for p in self.plaetze.values().filter(|p| p.modell != 0) {
            let ende = p.seit.saturating_add(now().saturating_sub(p.uhr));
            self.budget.stop(p.modell, ende)?;
            self.budget.origin = self.budget.origin.max(ende);
        }
        self.alte_sitzungen(boot::gewechselt)?;
        Ok(self)
    }
    fn alte_sitzungen(
        &mut self,
        gewechselt: impl Fn(&Path, u64, u32, u64) -> bool,
    ) -> io::Result<()> {
        let alt: Vec<_> = self
            .plaetze
            .iter()
            .filter(|(id, p)| {
                !self.baeume.contains_key(id)
                    && !p.lebt()
                    && gewechselt(&self.dir, **id, p.pid, p.start)
            })
            .map(|(&id, _)| id)
            .collect();
        for id in alt {
            // Die Zeit bis zum Wiederanlauf ist oben vorsichtig nachgebucht.
            self.platz_entfernen(id)?;
        }
        Ok(())
    }
    pub(super) fn platz_mib(&self, bus: u64) -> u64 {
        self.plaetze
            .values()
            .filter(|p| p.bus == bus)
            .fold(0, |s, p| s.saturating_add(p.mib))
    }
    /// Prozesse, deren Ende der Dienst nach einem Neustart abwarten muss.
    pub fn besitzer(&self) -> Vec<u64> {
        self.baeume.keys().copied().collect()
    }
    pub fn baum(&self, id: u64) -> Option<std::sync::Arc<baum::Baum>> {
        self.baeume.get(&id).cloned()
    }
    fn leer(&self, id: u64) -> bool {
        self.baeume.get(&id).is_some_and(|job| job.leer())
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
        if p.pid == 0 || !self.leer(id) {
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
                if p.modell != 0
                    || (p.pid != 0 && !self.leer(id))
                    || self.plaetze.values().any(|other| other.pid == pid)
                {
                    return Ok(ablehnung(diagnose::KONFLIKT));
                }
                let Ok(Some(start)) = prozess::start(pid) else {
                    return Ok(ablehnung(diagnose::KEIN_PROZESS));
                };
                let job = match baum::Baum::neu(pid, start) {
                    Ok(job) => job,
                    Err(e)
                        if e.get_ref()
                            .is_some_and(|inner| inner.is::<baum::KindAusserhalb>()) =>
                    {
                        return Ok(ablehnung(diagnose::KIND))
                    }
                    Err(_) => return Ok(ablehnung(diagnose::BAUM)),
                };
                self.baeume.insert(id, std::sync::Arc::new(job));
                (p.pid, p.start) = (pid, start);
                boot::merken(&self.dir, id, pid, start);
                p.angemeldet = stamp;
                p.halten_bis = None;
                antwort[1] = start;
            }
            12 => {
                let [_, modell, wunsch, mindest, ..] = f;
                if modell == 0 || mindest == 0 || mindest > wunsch.min(budget::LIMIT) {
                    return Ok(FALSCH);
                }
                if p.modell != 0 || !p.lebt() {
                    return Ok(ablehnung(diagnose::INAKTIV));
                }
                // Ein nur bereitgehaltenes Modell rechnet nicht und sperrt niemanden.
                let mut alt = self.items.values();
                if self.rechnet(modell) || alt.any(|l| l.model == modell && l.state != State::Warm)
                {
                    return Ok(BELEGT);
                }
                let Some(card) = cards.iter().find(|c| c.bus == p.bus) else {
                    return Ok(VORRANG);
                };
                let halten = p.halten_bis.unwrap_or_else(|| {
                    stamp.saturating_add(
                        stamp
                            .saturating_sub(p.angemeldet)
                            .saturating_mul(5)
                            .clamp(20_000, 180_000),
                    )
                });
                let druck = self.plan.pressure(p.bus, stamp);
                if card.temp.is_some_and(|v| v >= 70)
                    || (druck && stamp >= halten)
                    || self.plan.must_yield(p.bus, modell, stamp)
                {
                    return Ok(VORRANG);
                }
                // Kurze Schritte begrenzen auch im Grundbudget die Reaktionszeit.
                // Bestehende Clients mit längeren Mindestfristen respektieren.
                let wunsch = if mindest <= budget::EXTRA && card.temp.is_some() {
                    wunsch.min(budget::EXTRA)
                } else {
                    wunsch
                };
                let mut zeit = self.budget.rest(modell, stamp, wunsch);
                let bonus = zeit < mindest
                    && mindest <= budget::EXTRA
                    && self.frei(card, id, stamp)
                    && self
                        .budget
                        .allowed(modell, stamp, wunsch.min(budget::EXTRA), true);
                if bonus {
                    zeit = wunsch.min(budget::EXTRA);
                }
                if zeit < mindest && self.plan.waiting_on(p.bus, stamp, id) {
                    return Ok(VORRANG);
                }
                if zeit < mindest {
                    let warten = self.budget.warten(modell, stamp, mindest);
                    return Ok([3, warten, 0, 0, 0, 0, 0, 0]);
                }
                // Erst das volle Fenster buchen, dann rechnen. Ein Absturz
                // dazwischen kostet Rechenzeit, schenkt aber keine.
                antwort[2] = self.budget.book(modell, stamp, zeit, bonus)?;
                self.plan.grant(id, p.bus, modell);
                if bonus {
                    self.plan.zusatz(p.bus, zeit);
                }
                p.halten_bis = Some(halten);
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
        if f[7] > 300_000
            || (f[7] != 0 && (f[5] == 0 || f[6] == 0))
            || self.plaetze.contains_key(&id)
            || wunsch.iter().all(|&m| m == 0)
        {
            return FALSCH;
        }
        // Alte Clients liefern nur Größen. Gleiche anonyme Wünsche
        // sind dann nicht unterscheidbar. Neue Clients liefern Modell und Projekt.
        let key = if f[5] == 0 && f[6] == 0 {
            [0, *wunsch.iter().max().unwrap()]
        } else {
            [f[5], f[6]]
        };
        let mut vorrang = false;
        for (wahl, &mib) in wunsch.iter().enumerate().filter(|w| *w.1 != 0) {
            let karte = cards
                .iter()
                .filter(|c| c.bus != 0 && c.uuid != 0 && (f[1] == 0 || c.bus == f[1]))
                .filter(|c| {
                    if self
                        .plan
                        .first_place(c.bus, stamp)
                        .is_some_and(|k| k != key)
                    {
                        return false;
                    }
                    let reserve = if c.display { 1024 } else { 256 };
                    c.free.saturating_sub(self.pending(c.bus)) >= mib.saturating_add(reserve)
                })
                .filter(|c| {
                    let weicht =
                        c.temp.is_some_and(|t| t >= 70) || self.plan.must_yield(c.bus, 0, stamp);
                    vorrang |= weicht;
                    !weicht
                })
                .min_by_key(|c| (c.display, c.load, std::cmp::Reverse(c.free)));
            if let Some(c) = karte {
                self.plan.served(key);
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
        // Erst nach Prüfung sämtlicher Größen und Ausweichkarten Druck melden.
        // Eine Anfrage benötigt nur eine Karte. Nur dort Platz schaffen.
        let mut ziel = None;
        for &mib in wunsch.iter().filter(|&&m| m != 0) {
            ziel = cards
                .iter()
                .filter(|c| {
                    c.bus != 0
                        && c.uuid != 0
                        && (f[1] == 0 || f[1] == c.bus)
                        && c.temp.is_none_or(|t| t < 70)
                        && mib <= c.total.saturating_sub(if c.display { 1024 } else { 256 })
                        && (self.plan.pressure(c.bus, stamp)
                            || self.items.values().any(|l| l.bus == c.bus)
                            || self.plaetze.values().any(|p| p.bus == c.bus))
                })
                .min_by_key(|c| (c.display, c.bus));
            if ziel.is_some() {
                break;
            }
        }
        if let Some(c) = ziel {
            self.plan.blocked(c.bus, key, stamp, f[7]);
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
