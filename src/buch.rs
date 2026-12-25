//! Logische Zusagen innerhalb genau einer Sitzung. Keine Treiberallokation.
use std::collections::BTreeMap;
#[derive(Default)]
pub struct Buch(BTreeMap<String, (String, u64)>);
impl Buch {
    pub fn zeige(&self, out: &mut String) {
        use std::fmt::Write;
        for (id, (bus, n)) in &self.0 {
            writeln!(out, "Vormerkung {id} · {bus} · {n} MiB").unwrap();
        }
    }
    pub fn summe(&self, bus: &str) -> u64 {
        self.0
            .values()
            .filter(|(b, _)| b == bus)
            .map(|(_, n)| *n)
            .sum()
    }
    pub fn auftrag(
        &mut self,
        cmd: &str,
        free: impl Fn(&str) -> Option<u64>,
    ) -> Result<&'static str, &'static str> {
        let mut words = cmd.split_whitespace();
        let op = words.next().ok_or("Befehl fehlt")?;
        let id = words.next().ok_or("Auftragskennung fehlt")?;
        if id.len() > 64
            || !id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
        {
            return Err("Ungültige Kennung");
        }
        if op == "frei" && words.next().is_none() {
            return self
                .0
                .remove(id)
                .map(|_| "Freigegeben")
                .ok_or("Unbekannte Kennung");
        }
        if op != "reserviere" {
            return Err("Befehl unbekannt");
        }
        let bus = words.next().ok_or("PCI-Adresse fehlt")?;
        let amount = words
            .next()
            .and_then(|v| v.parse::<u64>().ok())
            .filter(|v| *v > 0)
            .ok_or("MiB müssen positiv sein")?;
        let budget = words
            .next()
            .map(|x| x.parse::<u64>())
            .transpose()
            .map_err(|_| "Restbudget ungültig")?
            .unwrap_or(u64::MAX);
        if words.next().is_some() {
            return Err("Zu viele Argumente");
        }
        if self.0.contains_key(id) {
            return Err("Kennung bereits vergeben");
        }
        let available = free(bus)
            .ok_or("Keine aktuelle Speicherangabe")?
            .saturating_sub(self.summe(bus));
        if amount > available.min(budget) {
            return Err("Zu wenig Speicher oder Restbudget");
        }
        self.0.insert(id.into(), (bus.into(), amount));
        Ok("Vorgemerkt")
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn konkurrierende_auftraege() {
        let mut b = Buch::default();
        let free = |_: &str| Some(8192);
        assert!(b.auftrag("reserviere A a 6000", free).is_ok());
        assert!(b.auftrag("reserviere B a 3000", free).is_err());
        assert!(b.auftrag("reserviere A b 1", free).is_err());
        assert!(b.auftrag("reserviere B b 3000 1000", free).is_err());
        assert!(b.auftrag("reserviere B b 3000", free).is_ok());
        assert!(b.auftrag("reserviere C a 1", |_| None).is_err());
        assert!(b.auftrag("reserviere C a 1", |_| Some(5000)).is_err());
        assert!(b.auftrag("frei A", free).is_ok());
        assert_eq!(b.summe("a"), 0);
        assert_eq!(b.summe("b"), 3000);
    }
}
