# GpuSchlopf · TENTAKEL 1.1 prüfen

Der Prüfstand untersucht zwei Fragen. Kann ein Client einen unklaren Auftrag
versehentlich wiederholen? Können zwei Clients gleichzeitig ein Rechenfenster
für dieselbe Modellkennung erhalten?

## Ausführen

Voraussetzungen sind Python 3, Rust Stable und [Blood 0.0.26](https://github.com/anomalyco/blood/releases/tag/v0.0.26).
Im Stammordner einmal die Abhängigkeiten aus den beiden Sperrdateien laden.

~~~sh
cargo fetch --locked
cd tests/blood
blood --frozen pkg fetch
python3 pruefen.py
~~~

Für weitere Durchläufe reicht im Stammordner `python3 tests/blood/pruefen.py`.
Unter Windows kann der Python-Befehl `py -3` heißen. Der Testlauf arbeitet
offline. Blood prüft die Modelle in der VM ohne Zugriff auf Geräte oder
Betriebsdaten. Danach laufen die Rust-Bibliothekstests mit simulierten Karten
und kurzlebigen Hilfsprozessen. Die drei zusätzlichen Tests in
[gegenprobe.rs](gegenprobe.rs) lädt das Skript in eine temporäre Kopie des
Rust-Pakets. Damit bleiben die in [Tray/r21.sha256](../../Tray/r21.sha256)
festgeschriebenen Quellen unverändert. Der reguläre Cargo-Build und die
bestehende Windows-CI benötigen kein Blood und starten diesen Prüfstand nicht.

## Prüfumfang

| Modell | Zustände | Übergänge | Absichtliche Fehlervarianten |
|---|---:|---:|---:|
| [Ein Auftrag](tentakel_tests.blood) mit bis zu zwei Schritten | 29 | 59 | 9 |
| [Zwei Clients](konkurrenz_tests.blood) mit derselben Modellkennung | 41 | 96 | 2 |

Die Breitensuche muss jeden erreichbaren Zustand des jeweiligen endlichen
Modells prüfen. Die Tests verlangen bei jeder Fehlervariante die erwartete
Regelverletzung und prüfen den kürzesten Gegenbeispielpfad. Die beiden
Modelle laufen getrennt. Ihre Zustandszahlen beschreiben keine gemeinsame
Suche über alle denkbaren Dienstabläufe.

- **Annahme.** Die Platzanfrage 21 kann noch auf die Messung warten. Erst der dauerhafte Eintrag entscheidet, ob 21 oder die Sperre 27 gewinnt. Eine unbekannte Kennung bei 20 reicht für einen Ersatzstart nicht aus.
- **Wiederanlauf.** Ein vor dem Neustart bewilligter Schritt 23 kann bereits gerechnet haben. Selbst wenn der Prozessbaum inzwischen beendet ist, bleibt der Ausgang ohne belegten Abschluss 26 unbekannt. Die Freigabe des Platzes und das Ergebnis sind getrennte Aussagen.
- **Startbestätigung.** Lehnt der Dienst 24 wegen eines fehlenden Messwerts ab, bleibt das Fenster offen. Ohne erfolgreiche 24 kann 25 den Schritt nicht schließen. Für den Abbruch gilt nach nachgewiesenem Stillstand 26 mit der Ursprungssitzung.
- **Konkurrenz.** Zwei Prozesse haben genügend Speicher für ihre Plätze. Für dieselbe Modellkennung darf nur ein Fenster offen sein. Weder Fristablauf noch Leitungsabbruch allein geben es frei. Nach 25 oder bestätigtem Prozessende muss der wartende Client unter den modellierten Bedingungen Schritt 1 noch anfragen können.

## Grenzen

Das erste Modell fasst verbindliche Absagen zusammen und lässt wirkungslose
Wiederholungen aus. Der Client behandelt eine erfolglose 24 als Anlass zum
Anhalten. Das Modell berücksichtigt auch, dass eine spätere 24 bei wieder
gültigen Sensorwerten technisch möglich ist. Im zweiten Modell sind die
erfolgreichen Meldungen 23 und 24 zusammengefasst. Beide Clients haben
ausreichend Zeitbudget, jeder benötigt genau einen Schritt.

Die Rust-Gegenproben steuern die Reihenfolge von Messung und Sperre, einen
Sensorausfall und die Übergabe zwischen zwei Clients direkt am Dienstkern.
Sie prüfen ausgewählte Abläufe aus den Modellen. Die vollständige Suche
gilt nur für die Modelle. Sie setzt kooperierende Clients und intakte
Betriebsbücher voraus. Treiber, echte GPU-Arbeit, beliebige Prozessbäume,
Transportfehler und vollständige zeitliche Garantien bleiben außerhalb des
Nachweises. Maßgeblich ist der [TENTAKEL-Vertrag](../../TENTAKEL.md).
