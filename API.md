# GpuSchlopf verwenden

**Referenz für r16 (0.16.0), Quellstand [99a3a05](https://github.com/Funcry241/GpuSchlopf/commit/99a3a0507a5b30556c40ae647836062ed92bfb60).** Diese Anleitung beschreibt den vorhandenen Windows-Dienst.
Die nächste Generation braucht vor jeder Anbindung einen eigenen freigegebenen
Stand dieser Dokumentation. Der [Kodex](KODEX.md) legt die Abnahme fest.
DepotSchlopf hat die frühere Anbindung mit
[PR #802](https://github.com/Funcry241/DepotSchlopf/pull/802) entfernt.
Die historischen Papierstarter sind keine Integrationsvorlage.

## Welchen Zugang brauche ich?

| Aufgabe | Zugang | Verantwortung des aufrufenden Programms |
|---|---|---|
| Ein eigener separater Prozess lädt das Modell | [Protokoll 4](#protokoll-4), Modul `leitung` | Server und Kinder, GPU-Auswahl, Schrittfristen, Abbruch |
| Der anfragende Prozess belegt die GPU selbst | [Protokoll 3](#protokoll-3), `Client` | Speicher selbst belegen, bestätigen, freigeben |
| Nur Zustand oder Bilanz lesen | `Client::snapshot`, `refresh`, `bilanz` | Alter und Verfügbarkeit berücksichtigen |
| Unabhängige Prüfung | [Beispiele und Abnahme](#beispiele-und-abnahme) | Testverzeichnis und Prozesse isolieren |

Pro Verbindung gilt genau eine Protokollversion. Die fachlichen Daten, die
Bewertung der Ergebnisse und die Entscheidung über lokale Weiterarbeit bleiben
im Hauptprogramm. Der Dienst koordiniert kooperierende Programme desselben
Benutzers. Er reserviert logisch, lädt keine Modelle, erzwingt keine Fristen
und kann Speicher anderer Anwendungen nicht sperren. Ein gemeldeter freier
Speicherwert ist keine Zusage.

### Voraussetzungen und Pfade

- Windows x64, für den echten Dienst ein verfügbarer NVIDIA-Treiber mit NVML
  und eine bis zehn erkannte Karten. Für synthetische Tests dient `serve`.
  Der lokale Build erfolgt gemäß [README](README.md). In r16 startet
  `gpuschlopf.exe --dienst` die Verwaltung einmal pro Benutzer.
  `--bilanz` liest die vorhandenen Zähler, der Aufruf ohne Parameter ist
  eine separate Diagnose. Konsolenausgaben sind kein API-Vertrag.
- Bei Startfehlern stderr erfassen. Exit 1 bedeutet Betriebsfehler,
  2 fehlende nutzbare Hardware oder Treiber, 3 laufende Instanz und 4
  Startproblem mit Daten, Rechten oder Kommunikation. Bei 3 die vorhandene
  Instanz ansprechen. Bei 2 oder 4 zuerst die Ursache beheben. Bei 1 oder
  unerwartetem Abbruch erst die alte Belegung klären und mit wachsendem Abstand
  erneut versuchen. Ein gestarteter Prozess allein belegt keine Bereitschaft.
- **Zwei unterschiedliche Pfade.** Für `Platz` ist `heim` der Ordner
  `%LOCALAPPDATA%`. Das Modul hängt `.gpuschlopf` selbst an.
  `gpuschlopf::home()?` liefert bereits den Unterordner für `Client::connect`
  und `serve`. Ihn nicht nochmals an `Platz` übergeben.
- Für den separaten Prozess kann [src/leitung.rs](src/leitung.rs) unverändert
  als `mod leitung;` in ein Rust-Projekt übernommen werden. Es benötigt nur
  `std`. Alternativ die Bibliothek am geprüften Stand einbinden und
  `gpuschlopf::leitung` verwenden. Für `Client` ist die Bibliothek nötig.
  Ein lokales Beispiel für nebeneinanderliegende Quellordner folgt unten.
  Den tatsächlich geprüften Stand einschließlich der Abhängigkeiten fixieren.

```toml
[dependencies]
gpuschlopf = { path = "../GpuSchlopf" }
```

## Protokoll 4

### Eingaben und öffentliche Rust-Aufrufe

Alle Methoden arbeiten synchron. Nicht auf dem UI-Thread aufrufen.
Ein `Platz` gehört genau einer Verbindung. Aufrufe nacheinander ausführen.
Die nachfolgenden Kurzformen verwenden `std::path::Path` und
`std::time::Duration`.

| Aufruf | Rückgabe und Wirkung |
|---|---|
| `kennung(digest: &str)` | `Option<u64>`. 64 Hexzeichen, optionales Präfix `sha256:`. Erste 16 Hexzeichen als Zahl. Ungültige Eingabe oder Wert null ergibt `None`. Keine Datei- oder Integritätsprüfung. |
| `Platz::anfragen(heim: &Path, groessen: &[u64])` | `Result<Platz, Absage>`. Kurzform mit Modell 0, eigener Prozess-ID als Projekt und ohne Termin. |
| `Platz::anfragen_fuer(heim, groessen, modell: u64, projekt: u64)` | Gleiche Rückgabe. Stabiles Kennungspaar für Konkurrenz und Wiederholungen, ohne Termin. |
| `Platz::anfragen_mit_takt(heim, groessen, modell, projekt, erneut: Duration)` | Gleiche Rückgabe. Kündigt bei Ablehnung den nächsten eigenen Versuch an. Kein automatischer Aufruf. |
| `Platz::ueber(leitung, groessen, modell, projekt, erneut: u64)` | Gleiche Rückgabe. Bereits offener Kanal mit `Read + Write + Send + 'static`, Termin in Millisekunden. Für Testgegenstellen oder eigenen Transport. Führt den Gruß selbst aus. |
| `platz.besitzer(pid: u32)` | `Result<(), Absage>`. Bindet den eigenen, noch nicht ladenden Modellprozess an den Platz. |
| `platz.rechnen(modell: u64, wunsch: Duration, mindestens: Duration)` | `Result<Duration, Absage>`. Gewährte Zeit für genau einen Schritt. |
| `platz.fertig()` | `Result<Duration, Absage>`. Vom Dienst abgerechnete Dauer dieses Schritts. Der Platz bleibt reserviert. |

Die drei Instanzmethoden benötigen `&mut self`. `platz.karte: String` ist
die GPU-UUID im Format `GPU-xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx`.
`platz.wahl: usize` ist der **nullbasierte Index** in `groessen`.
Weder Feld ist eine frei wählbare Einstellung. Die bestätigte Größe ist
`groessen[platz.wahl]`, die PCI-Nummer ist kein Geräteindex.

### Lebenslauf eines Auftrags

1. **Vorbereiten.** Dateien herunterladen, prüfen und die benötigten
   Speichergrößen ermitteln, bevor eine Karte blockiert wird. Eigene Endpunkte
   auf Konflikte prüfen. Keine fremden Prozesse übernehmen oder beenden.
2. **Platz anfragen.** Ein bis drei positive Größen in MiB nach Präferenz
   angeben. Null überspringt einen Eintrag, ausschließlich Nullen sind ungültig.
   Jede Alternative muss tatsächlich ausführbar sein. Bei Erfolg den Umfang
   entsprechend `wahl` wählen. Eine Platzbestätigung ist keine Rechenzusage.
3. **Server anmelden.** Nur den eigenen Server mit der erhaltenen UUID starten.
   Falls die Laufzeit `CUDA_VISIBLE_DEVICES` auswertet, die Variable nur am
   Kindprozess setzen. Die tatsächliche Gerätewahl prüfen. Vor Modellstart
   und vor Erzeugen von Runnern `besitzer` mit der Server-PID aufrufen.
   Ein bereits belegter Prozess, fehlende Rechte oder Kinder außerhalb des
   Windows-Jobs können die Anmeldung verhindern. Dann den eigenen Start
   zurücknehmen. Kann eine Laufzeit diese Reihenfolge nicht einhalten, ist
   ihre Anbindung ungeklärt.
4. **Schritt buchen.** Nach bestätigter Anmeldung für jeden Rechenschritt
   `rechnen` mit der tatsächlichen Modellkennung aufrufen. Vor dem Aufruf
   eine monotone Uhr starten. Die Rückgabe ist die Obergrenze, einschließlich
   vorsichtiger Berücksichtigung der verstrichenen Aufrufzeit.
   Die kürzere Grenze aus eigener Frist und Zusage gilt. Kein paralleler
   zweiter Schritt auf demselben Platz.
5. **Schritt abschließen.** Nur nach vollständiger Antwort oder bestätigter
   Entladung genau einmal `fertig` melden. Keinen Erfolg im Fehlerpfad oder
   beim bloßen Ablauf eines Timers vortäuschen. Die fachliche Gültigkeit
   entscheidet das Hauptprogramm. Für den nächsten Schritt bei 4 fortsetzen.
6. **Platz räumen.** Eigenen Server und alle Runner geordnet beenden,
   Ende prüfen und den Platz mit `drop(platz)` verwerfen. Es gibt kein
   `Platz::release`. Solange die Verbindung offen bleibt, kann der Platz nach
   bestätigtem Prozessende für einen Ersatzprozess bestehen bleiben.
   Bei unklarem Ende keinen Ersatz starten.

### Fehler und Wiederholung

| `Absage` | Bedeutung | Reaktion des Hauptprogramms |
|---|---|---|
| `Fehlt` | Adresse fehlt, ist ungültig oder die Pipe lässt sich nicht öffnen. Auch eine überlastete Pipe ist möglich. | Vor Arbeitsbeginn den unabhängigen lokalen Weg nur bei geklärter Belegung wählen. Sonst CPU oder späterer Versuch. Kein Beweis für einen beendeten Dienst. |
| `Belegt` | Kein passendes Angebot, fehlende Gerätewerte, Wartende oder dasselbe Modell rechnet bereits. | Kein Ausweichen auf eine unkoordinierte GPU. Unnötig gehaltenen Platz räumen und später mit demselben Paar erneut anfragen. |
| `Pause(d)` | Die Mindestzeit steht nicht zur Verfügung. | Prozessgruppe beenden, Platz aufgeben, frühestens nach `d` erneut versuchen. |
| `Vorrang` | Karte fehlt, muss abkühlen oder zugunsten anderer Arbeit geräumt werden. | Kein neues Paket beginnen. Vorhandene Prozessgruppe beenden und Platz aufgeben. |
| `Verloren` | Fehler ab Aufbau der Leitung, ausbleibende Antwort oder Abbruch. | Kein neues Paket. Angefangene Arbeit sicher stoppen, eigene Prozesse prüfen, alte Leitung verwerfen. Ein Auftrag kann trotz fehlender Antwort gebucht sein. |
| `Ungueltig` | Ungültige Eingabe, Grußversion, Geräteantwort, PID oder Reihenfolge, auch unbekannter Status. | Zustand und Eingaben prüfen, eigenen Start zurücknehmen. Kein blindes Wiederholen. |

- Bei allen Fehlern zuerst klären, was bereits läuft. Keine versehentlich
  doppelte Ausführung und keine doppelte Verbuchung. Die letzte vollständige
  Antwort ist entscheidend. Ein späterer Dienststart übernimmt keine
  Verbindung des alten Clients.
- `ERROR_PIPE_BUSY` führt beim Öffnen zu höchstens 20 Versuchen mit je 10 ms
  Pause. Bei anderen Öffnungsfehlern endet der Versuch sofort. Der Hilfsthread
  hat je Antwort eine Wartefrist von 3 s. Gruß und Platzanfrage sind zwei
  Nachrichten. Dies ist keine Gesamtfrist für Verbindungsaufbau, Datei-I/O
  und beide Antworten. Ein Timeout beendet keinen Modellprozess.
- Nach Anmeldung genügt das Schließen der Leitung allein nicht. Der Dienst
  prüft unter Windows das Ende des gesamten Jobs. Ohne `fertig` bleibt ein
  offenes Fenster bis zum erkannten Prozessende im Zeitbuch aktiv,
  auch bei Fristüberschreitung. Nach Neustart gelten die Wiederanlaufregeln
  in [DIENST.md](DIENST.md). Fehlender Nachweis, ein freier Port oder eine
  gesunkene GPU-Last rechtfertigen keine Entsperrung. Buchdateien nie zur
  vermeintlichen Reparatur löschen.

### Zeit, Speicher und Konkurrenz

- Für wiederholte Anfragen pro Projekt und Modell dasselbe Paar verwenden,
  nur eine offene Anfrage je Paar. Für `rechnen` zählt die tatsächliche
  Modellkennung ungleich 0, unabhängig vom Wartelisteneintrag.
  `erneut` ist null oder 1 bis 300000 ms mit beiden Kennungen ungleich 0.
  Dauerwerte auf ganze Millisekunden abstimmen. Bruchteile werden abgerundet.
- Der Dienst kann Bedarf für **eine** geeignete Karte vormerken. Bis zu
  1024 Einträge, 65 s mit Modellkennung, sonst 30 s. Mit angekündigtem
  Termin wirkt die Vormerkung frühestens 20 s vorher und endet 5 s danach.
  Bei einer Ablehnung besteht weder eine Zuteilungsgarantie noch eine
  automatische Wiederholung. Bei Erfolg entfällt der eigene Eintrag.
- Der Dienst prüft die Größen in der angebotenen Reihenfolge. Unter passenden
  Karten bevorzugt er eine ohne Anzeige, dann geringere Last, dann mehr freien
  Speicher. Er berücksichtigt Vormerkungen und lässt 1024 MiB mit Anzeige
  oder 256 MiB ohne Anzeige frei. Bei Protokoll 4 zieht er den ganzen Platz
  bis zur Freigabe zusätzlich ab. Das Betriebssystembudget des tatsächlich
  rechnenden Prozesses muss das Projekt selbst beachten.
- Für `rechnen` gilt in ms `1 <= mindestens <= min(wunsch, 180000)`.
  Grundbudget pro Modell über alle Karten zusammen sind 180 s je gleitenden
  600 s. Bei bekannter Temperatur und einer Mindestzeit bis 20 s wird auch
  die Grundzusage auf höchstens 20 s gekürzt. Zusatzzeit gibt es nur in Paketen
  bis 20 s bei bekannter Temperatur unter 70 °C, ohne weitere Platzinhaber
  oder wartenden Bedarf. Ab 70 °C gibt es keine neue Zusage. Unbekannte
  Temperatur erlaubt nur das Grundbudget. Der Dienst überwacht laufende
  Rechnungen nicht fortlaufend.
- Bei der ersten Rechenzusage beträgt die Haltezeit das Fünffache der
  seit Anmeldung verstrichenen Zeit, begrenzt auf 20 bis 180 s.
  Sie schützt nur vor gewöhnlichem Platzdruck. Vorrang, Temperatur und
  Zeitbudget bleiben wirksam. An Schrittgrenzen kontrolliert weiterarbeiten.
  Vor der Zusage wird das ganze Fenster gebucht, `fertig` rechnet mindestens
  1 ms und auch Überziehungen ab. Die Rückgabe ist keine reine GPU-Laufzeit.

### Nachrichtenformat und eigene Testgegenstellen

`Rahmen = [u64; 8]`, genau 64 Byte je Nachricht, Little Endian, Wort 0 zuerst.
Das Adressfeld in `.gpuschlopf/adresse` enthält `gpuschlopf-` und
Dezimalziffern ohne Zeilenumbruch. Protokoll 4 öffnet unter Windows ausschließlich
`\\.\pipe\<Adresse>`. Nach jeder Anfrage eine vollständige Antwort lesen.
Keine Vermischung von Protokollen. Ungenutzte Anforderungswörter sind null.
Nur bei Erfolg die nachstehenden Antwortfelder auswerten.

| Anfrage, Wörter 0 bis 7 | Erfolgsantwort, Wörter 0 bis 7 |
|---|---|
| `[0,4,0,0,0,0,0,0]` | `[0,4,Generation,Verbindungs-ID,0,0,0,0]` |
| `[10,PCI,A,B,C,Modell,Projekt,erneut_ms]` | `[0,PCI,MiB,Index,UUID_hoch,UUID_tief,frei_MiB,0]` |
| `[11,PID,0,0,0,0,0,0]` | `[0,Prozessstart,0,0,0,0,0,0]` |
| `[12,Modell,Wunsch_ms,Minimum_ms,0,0,0,0]` | `[0,Dauer_ms,internes_Ende,0,0,0,0,0]` |
| `[13,0,0,0,0,0,0,0]` | `[0,berechnete_ms,0,0,0,0,0,0]` |

Der Rust-Adapter sendet PCI 0 für automatische Wahl. Bei Erfolg müssen PCI,
gewählte Größe und UUID ungleich null sein und die Größe zum Index passen.
`frei_MiB` ist der Treiberwert. Der Prozessstart ist ein Identitätsmerkmal.
Das interne Ende ist kein Unix-Zeitpunkt. Fehlerstatus 1, 2, 3 und 4 entsprechen
`Ungueltig`, `Belegt`, `Pause` und `Vorrang`. Bei 3 steht die Wartezeit
in Millisekunden in Wort 1. `Fehlt` und `Verloren` entstehen lokal.
Nummer 14 ist dem Dienst vorbehalten. Die Verbindung zum Abschluss schließen.

Quellen sind [der Adapter](src/leitung.rs), [die Platzverwaltung](src/ledger/platz.rs),
[das Zeitbuch](src/budget.rs) und [die Windows-Prozessgruppe](src/baum.rs).

## Protokoll 3

`gpuschlopf::Client` gehört in den Prozess, der den Grafikspeicher selbst belegt.
Für einen separaten Modellprozess Protokoll 4 verwenden. Eine Verbindung trägt
höchstens eine Zusage. Alle Aufrufe außer `snapshot` sind synchron, ohne eingebaute
Antwortfrist. Daher keine blockierenden Aufrufe im UI-Thread.

### Verbindung und Lagebild

`Client::connect(dir: &Path) -> io::Result<Client>` liest die Adresse aus dem
von `home()` gelieferten Verzeichnis, handelt Version 3 aus,
öffnet das Lagebild dieser Dienstgeneration und sperrt die Clientdatei.
`home() -> io::Result<PathBuf>` enthält bereits `.gpuschlopf` unter
`LOCALAPPDATA` (Windows) bzw. `HOME`. `now() -> u64` liefert Unix-Millisekunden.

`snapshot(&self) -> Option<[u64; 63]>` liest ohne Treiberaufruf. Nach 32
erfolglosen Leseversuchen kommt `None`. Index 0 ist die Messzeit in Unix-ms,
Index 1 die Anzahl der Karten. Für Karte i ab Index `2 + 6*i` folgen PCI-Kennung,
Gesamt- und freier Treiberspeicher in MiB, Last in Prozent (101 unbekannt),
Anzeige aktiv (0/1) und vorgemerkte MiB. Nur die gemeldeten Zeilen lesen,
höchstens zehn. Freier Speicher ist keine Zusage. Ein älteres Lagebild kann
auch nach Dienstende lesbar bleiben. Bei Zweifel `refresh()` und dann erneut
`snapshot()` aufrufen.

### Auftrag und Antworten

`Job` hat fünf `u64`-Felder und einen Schalter. `bus` ist die PCI-Kennung
oder 0 für automatische Wahl. `mib` ist der positive Gesamtbedarf,
`model` die stabile Modellkennung ungleich 0, `headroom` das verfügbare
Prozessbudget in MiB (mindestens `mib`), `duration_ms` die Zeit für den
gesamten Auftrag (1 bis 180000 ms). `interactive: bool` kennzeichnet
interaktive Arbeit. Das Projekt prüft sein reales Budget selbst.

Die folgenden Methoden benötigen `&mut self` und liefern `io::Result<Frame>`,
sofern nichts anderes angegeben ist. `Frame = [u64; 8]` umfasst 64 Byte,
Wörter in Little Endian, Indizes ab 0. Bei `Ok(r)` immer `r[0]` prüfen.
Nur 0 bestätigt den jeweiligen Aufruf.

| Methode | Nr. | Bedeutung und erfolgreiche Antwort |
|---|---|---|
| `refresh()` | 1 | Messung anfordern. Wörter 1 und 2 liefern Messzeit und Kartenanzahl. |
| `request(job)` | 2 | Einen Auftrag anmelden. Antwort unten. |
| `reserve(bus, mib, model, headroom)` | 2 | Wie `request` mit 1000 ms, Hintergrund. |
| `batch(job, count)` | 2 | Ein gemeinsames Budget für `count: NonZeroU16` Aufgaben. Der Client führt sie aus. |
| `external(job)` | 2 | Altweg für externe Prozesse. Bei Verbindungsverlust bleibt die Zusage auch über einen Neustart gesperrt. |
| `occupied()` | 3 | Erst nach vollständiger eigener Belegung vor Fristende. Der Dienst prüft den Rückgang des freien Speichers. Bei Ablehnung nicht rechnen. |
| `warm()` | 4 | Nach `occupied` oder erfolgreichem `resume` die Rechnung pausieren und den Speicher behalten. |
| `resume(duration_ms)` | 7 | Nur aus dem warmen Zustand. Neues Zeitfenster mit Ende in Wort 4. Bei Status 3 entladen und freigeben. |
| `release()` | 5 | Zusage nach tatsächlicher Speicherfreigabe zurückgeben, auch bei ungenutzter Zusage. |
| `finish(elapsed)` | 5 | Wie `release`, zusätzlich gemessene `Duration` zum Laufzeitvergleich melden. Werte außerhalb 1 bis 180000000 µs fließen nicht in die Schätzung ein. |
| `cancel()` | 6 | Nur Wartelisteneintrag entfernen. Eine Zusage bleibt bestehen. |
| `ram_ready(model, mib)` | 8 | Eine RAM-Meldung pro Verbindung ersetzen. 0 MiB oder Verbindungsschluss entfernt sie. Antwortwörter 1 und 2 sind Modell und MiB. |
| `ram_mib(model)` | 9 | `io::Result<u64>` mit der größten gemeldeten MiB-Zahl oder 0. Kein Speichertransfer. |
| `bilanz(bus)` | 15 | Für eine konkrete Karte seit Dienststart. Wörter 1–7 sind PCI, Zusagen, Modellwechsel, Anzahl und Summe gültiger Lastwerte, zugesagte Zusatzzeit in ms und Reservefeld. Unbekannte Karte führt zu `Err`. |

`Job::frame(self)` liefert `[2, bus, mib, model, headroom, duration_ms, interactive, 0]`
mit dem Schalter als 0 oder 1. `batch` setzt Wort 7 auf die Anzahl, `external`
setzt dort Bit 63. Bei Zusage folgen auf Status 0 die Wörter PCI, MiB, Modell,
exklusives Ende in Unix-ms, Anzahl, Laufzeitschätzung in µs (0 unbekannt)
und Aufwand der Buchschreibvorgänge in ns. Die Schätzung gilt ab drei gültigen
Messungen für dasselbe Modell, dieselbe Karte und Stapelgröße im Dienstlauf.
Die Anwendung muss selbst vor Fristende stoppen und zusätzlich eine monotone
Uhr verwenden. Ein Zeitablauf gibt keinen Speicher frei.

- **1** bedeutet abgelehnt. Reihenfolge, Eingaben, Sperre und tatsächliche
  Speicherbelegung prüfen. Eine bestehende Zusage bleibt zu klären.
- **2** bedeutet warten. Die identische Anfrage auf derselben Verbindung
  innerhalb von 30 s erneuern oder mit `cancel()` zurückziehen. Kein aktives Warten.
- **3** bedeutet Pause oder Vorrang eines anderen Auftrags. Protokoll 3
  liefert keine verlässliche Wartezeit. Erst bei neuem Anlass wieder anfragen.
- **E/A-Fehler** können die Zusage offenlassen. Keine neue GPU-Arbeit beginnen.
  Eigene Ressourcen sicher räumen und das alte Lagebild verwerfen. Ein
  `Client` mit möglicher aktiver Zusage behält beim Fallenlassen die Sperre
  bis zum Prozessende. Eine neue Verbindung übernimmt keine alte Zusage.

### Exporte für Dienst und lokale Tests

- `serve(dir: PathBuf, sense: impl FnMut() -> Vec<Card>) -> io::Result<()>`
  betreibt den Dienst blockierend mit eigener Datenablage. Die erste Messung
  muss 1 bis 10 Karten liefern. `Card` enthält `bus, free, total, load`
  (je `u64`), `temp: Option<u32>` in °C, `display: bool` und
  `uuid: u128` (0 unbekannt). `abbruch(&io::Error) -> Option<Abbruch>`
  erkennt `LaeuftBereits`, `KeineKarte` und `Anlauf`. Ein Betriebsfehler
  nach dem Start hat keine dieser Startklassifikationen.
- `Plan::default()` ist ein lokaler Planer ohne Dienstbuchung. `submit(id, job.frame(), t)` reiht ein oder erneuert den Eintrag für 30000 ms. `t`
  ist die monotone Zeit in ms. Abgelaufene Einträge werden bei `submit`
  bereinigt. `first(bus, space, loaded)` liefert die gewählte ID als
  `Option<u64>` für verfügbare MiB und geladene Modellkennungen (`&[u64]`).
  `grant(id, bus, model)` zählt die Auswahl und entfernt den Eintrag.
  `cancel(id)` entfernt ihn ohne Zuschlag. Das ersetzt keine Speicherzusage.

Quellen sind [src/lib.rs](src/lib.rs), [src/plan.rs](src/plan.rs),
[src/ledger.rs](src/ledger.rs) und [src/learn.rs](src/learn.rs).

### Rahmen von Protokoll 3

`Client` übernimmt die Dateisperre und die folgenden Nachrichten. Nach dem
Gruß `[0,3,0,0,0,0,0,0]` liefert der Dienst `[0,3,Generation,ID,0,0,0,0]`.
Eine selbst geschriebene Pipe ohne Sperre ist kein Ersatz für den Client.
Neben der Nummer in Wort 0 und dem oben beschriebenen Aufruf 2 gelten
folgende Eingaben. Alle nicht genannten Anforderungswörter sind null.

| Nr. | Weitere Eingaben | Ergebnis bei Status 0 |
|---|---|---|
| 1, 6 | keine | Messzeit und Anzahl bzw. nur Bestätigung |
| 3, 4 | keine | Wörter 1 bis 4 enthalten PCI, MiB, Modell und bisheriges Fensterende |
| 5 | Wort 5 ist 0 oder Laufzeit in µs | PCI, MiB und Modell der beendeten Zusage. Wort 4 nicht als neue Frist verwenden. |
| 7 | Wort 5 ist die Dauer in ms | PCI, MiB, Modell und neues Fensterende |
| 8 | Wörter 2 und 3 sind MiB und Modell | Modell und MiB |
| 9 | Wort 3 ist das Modell | größte Meldung in Wort 1 |
| 15 | Wort 1 ist PCI | Kartenbilanz wie oben |

Die Nummern 10 bis 13 sind ausschließlich für Version 4. Die Versionsnummer
der Leitung ist unabhängig von der Paketversion. Eine erfolgreiche Verbindung
bestätigt noch keine Unterstützung jedes später ergänzten Aufrufs.

### Entscheidungen und Messgrenzen

Bei der regulären Auswahl haben interaktive Aufträge und innerhalb derselben
Priorität bereits geladene Modelle Vorrang. Nach 16 Zusagen für dasselbe Modell
kann ein anderes passendes Modell vorgezogen werden. Die Kartenauswahl
berücksichtigt Anzeige, Last und freien Speicher. Vergleichbare Schätzungen
für alle Karten erlauben eine Gewichtung nach Laufzeit. Es gibt keine Garantie
einer bestimmten Karte bei automatischer Auswahl.

Auch hier gelten die Speicherreserve und die Temperaturgrenze aus Protokoll 4.
Bei einer neuen Zusage oder Wiederaufnahme wird ein Fenster in angefragter
Größe benötigt. Ohne ausreichendes Grundbudget kommt nur bei freier Karte
und bekannter Temperatur unter 70 °C Zusatzzeit bis 20 s infrage.
`warm` pausiert das Zeitfenster und hält die Belegung. Ein Treiberabgleich
bei `occupied` vermeidet den zusätzlichen Speicherabzug, beweist aber keine
exklusive Nutzung durch den Antragsteller.

In r16 gilt für beide Versionen dieselbe Regel. Vor Buchungen kann der Dienst Messungen
unter 250 ms wiederverwenden. Bei `warm` und `fertig` kann er ab 210 ms
eine Folgemessung vorziehen. Die Bilanz zählt Modellkennungen und Stichproben.
Ein Wechsel ist kein Beweis für einen Ladevorgang. Aus der Bilanz allein folgt
keine Zeit- oder Energieersparnis.

## Beispiele und Abnahme

### Ein konkreter Durchlauf mit separatem Prozess

Ein Testverbraucher bietet `[20480, 7168]` MiB an. Antwortindex 1 bedeutet
7168 MiB. Passt die kleinere Variante nicht, verwirft er den Platz vor dem
Prozessstart. Andernfalls startet er seinen Server auf der bestätigten UUID,
meldet die PID an und wartet auf die Bestätigung. Er fragt 92 s mit mindestens
10 s an. Bei bekannter Temperatur kann er dafür nur 20 s erhalten. Er plant
nach der tatsächlichen Zusage. Meldet der Server den vollständigen Abschluss
nach rund 5 s, liefert `fertig()` die abgerechnete Dauer. Bei einem
Verbindungsabbruch nach der Buchung entfällt diese Erfolgsmeldung.
Der Testverbraucher prüft dann den Prozessbaum vor einem weiteren Versuch.

### Kurze Rust-Beispiele

Dieses vollständige `main` liest den vorhandenen Stand mit der oben
eingebundenen Bibliothek. Der Dienst muss bereits laufen. Für eine
explizit neue Messung vor `snapshot` den Status von `refresh` prüfen.

```rust
use gpuschlopf::{home, Client};
use std::io;

fn main() -> io::Result<()> {
    let client = Client::connect(&home()?)?;
    let lage = client.snapshot()
        .ok_or_else(|| io::Error::other("Kein konsistenter Stand"))?;
    for karte in lage[2..].chunks_exact(6).take(lage[1] as usize) {
        println!("PCI {:08x}, frei {} MiB, vorgemerkt {} MiB",
                 karte[0], karte[2], karte[5]);
    }
    Ok(())
}
```

Der folgende Ausschnitt zeigt den Einstieg mit einem separaten Prozess.
`heim` ist der **übergeordnete** Ordner. `projekt` muss unter den beteiligten
Programmen eindeutig sein. Der Aufrufer behält den zurückgegebenen Platz
während des gesamten Prozesses. Vor dem Anfordern müssen die angebotenen
Varianten und ihre Speichergrenzen feststehen.

```rust
use gpuschlopf::leitung::{kennung, Absage, Platz};
use std::{path::Path, time::Duration};

fn platz_fuer(heim: &Path, digest: &str, projekt: u64,
              groessen: &[u64]) -> Result<(Platz, u64), Absage> {
    let modell = kennung(digest).ok_or(Absage::Ungueltig)?;
    let platz = Platz::anfragen_fuer(heim, groessen, modell, projekt)?;
    Ok((platz, modell))
}

// Erst nach erfolgreichem platz.besitzer(server.id()) aufrufen.
fn restzeit(platz: &mut Platz, modell: u64) -> Result<Duration, Absage> {
    let start = std::time::Instant::now();
    let zeit = platz.rechnen(modell, Duration::from_secs(92),
                             Duration::from_secs(10))?;
    Ok(zeit.saturating_sub(start.elapsed()))
}
```

Eine Restzeit von null bedeutet, dass bereits ein Fenster gebucht wurde,
aber kein weiterer Schritt mehr hineinpasst. Dann keine Arbeit beginnen.
Das Modell sicher entladen und den Abschluss erst bei bestätigtem
Ende melden. Wie der Aufrufer die Gruppe räumt und den Platz abgibt, zeigt
[der vollständige Integrationstest](tests/leitung.rs).

### Ausführbare Referenzen

Die folgenden Tests laufen aus einem vollständigen Checkout von GpuSchlopf
mit Rust Stable. Sie benötigen keine Änderungen an einem Hauptprogramm.
Die Kommandos dienen der Entwicklung. Die Bedienung der künftigen Installation
erfordert keine Konsole.

```text
cargo test --release --locked --lib leitung::
cargo test --release --locked --test leitung
cargo test --release --locked --test baum
cargo test --release --locked --test dienst
cargo test --release --locked --test start
cargo test --release --locked --lib ledger::platz::
```

| Referenz | Was der Integrator prüfen kann |
|---|---|
| [Adapter und Testgegenstelle](src/leitung.rs) | Gruß, falsche Version, ungültige Auswahl, Pause, besetzte Pipe und Kennungen |
| [Vollständiger Ablauf](tests/leitung.rs) | Fehlender Dienst, UUID, Besitzer, zwei Schritte, Verbindungsverlust und spätere Freigabe |
| [Prozessbaum unter Windows](tests/baum.rs) | Vorhandenes Kind und ein weiterlaufendes Kind nach Serverende |
| [Client und Wiederanlauf](tests/dienst.rs) | Lagebild, Konkurrenz, Stapel und RAM-Meldungen bei Protokoll 3 |
| [Prüfprogramm](examples/pruefung.rs) | Neustart und Clientabbruch mit eigenem Testverzeichnis |
| [Start](tests/start.rs) | Einordnung von Startfehlern |
| [Platzverwaltung](src/ledger/platz/tests.rs) | Abrechnung, Wärme, Vorrang, Abstürze, Sitzungswechsel und Konkurrenz |

Die Referenzen verwenden simulierte Hardware oder Testprozesse. Sie ersetzen
keine Messung am Zielrechner. Unter Windows die Prozessgruppe zusätzlich
mit der tatsächlich vorgesehenen Laufzeit prüfen. Ein bestandener Test mit
einer Attrappe allein gibt keine Anwendung frei.

### Checkliste vor genau einem Integrationspatch je Hauptprogramm

Das künftige Zielprogramm bleibt bis zum Abschluss der Vorprüfung unverändert.
Ein unabhängiger Testverbraucher muss die vorgesehene Schnittstelle nur mit
der zugehörigen Dokumentation benutzen können. Für jeden Punkt festhalten,
welche Programmstände, Betriebssysteme und Treiber geprüft wurden und welchen
Nachweis es gibt. Fehlende Nachweise bleiben offen.

- [ ] **Vertrag.** Freigegebenen Quellstand, Version, Transport, Modulbezug,
  benötigte Rechte und unterstützte Kombinationen benennen. Jede verwendete
  Funktion einschließlich Fehlerpfaden mit einem ausführbaren Beispiel abdecken.
- [ ] **Unabhängigkeit.** Derselbe Auftrag endet mit, ohne und bei Ausfall
  des Dienstes sicher und genau einmal. Testen, was vor und nach der
  Reservierung, beim Anmelden, während der Rechnung sowie vor und nach der
  Abschlussmeldung passiert. Nur das Hauptprogramm entscheidet über das Ergebnis.
- [ ] **Konkurrenz.** Zwei Verbraucher, gleiche und unterschiedliche
  Modellkennungen, voller Speicher, fehlende Messwerte, abgelehnte Anmeldung,
  Temperaturgrenze und zu kurze Restzeit. Keine Doppelvergabe. Keine
  automatische Übernahme fremder Prozesse.
- [ ] **Wiederanlauf.** Clientabbruch, Serverende mit lebendem Kind,
  Dienstneustart und echter Windows-Neustart. Auch bei unklarer Belegung
  kein zweiter Start. Keine Wiederverwendung einer alten Verbindung.
- [ ] **Versionen und Rückbau.** Jeweils alten und neuen Client gegen alten
  und neuen Dienst prüfen. Dazu laufende Arbeit beim Update, Abbruch des
  Updates, Rückkehr zur vorherigen Version und Rücknahme des Integrationspatches
  testen. Historische Buchformate gemäß [DIENST.md](DIENST.md) getrennt
  halten. Keine Bearbeitung des Journals durch den Client.
- [ ] **Nutzen.** Vorher festgelegten Grenzwert bei gleichwertigen Ergebnissen
  mit und ohne Koordination am Zielrechner prüfen. Dachs prüft den Entwurf
  unabhängig vor der Umsetzung der neuen Generation.

Erst danach die optionale Anbindung einschließlich Aufrufstellen, Tests,
Fehlerbehandlung, Dokumentation und Rückbau in **einem** Patch je Programm
vorlegen. Den Patch vor Übernahme mit dem echten Hauptprogramm prüfen.
Ein fehlender Vertragspunkt führt zurück zur Vorbereitung in GpuSchlopf.
Die vorliegende Referenz dokumentiert r16 und erteilt keine Freigabe zur
erneuten Anbindung von DepotSchlopf.
