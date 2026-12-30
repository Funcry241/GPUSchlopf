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
blood pkg fetch
python3 pruefen.py
~~~

Für weitere Durchläufe reicht im Stammordner `python3 tests/blood/pruefen.py`.
Unter Windows kann der Python-Befehl `py -3` heißen. Der Testlauf arbeitet
offline. Blood prüft die Modelle in der VM ohne Zugriff auf Geräte oder
Betriebsdaten. Danach baut das Skript das Prüfprogramm des Dienstes und
startet die TENTAKEL-Tests mit simulierten Karten und kurzlebigen
Hilfsprozessen, einschließlich der fünf Tests in
[gegenprobe.rs](gegenprobe.rs). Diese fünf laufen auch in der Windows-CI,
die Modelle selbst nicht.

## Prüfumfang

| Modell | Zustände | Übergänge | Absichtliche Fehlervarianten |
|---|---:|---:|---:|
| [Ein Auftrag](tentakel_tests.blood) mit bis zu zwei Schritten | 43 | 104 | 12 |
| [Zwei Clients](konkurrenz_tests.blood) mit derselben Modellkennung | 68 | 252 | 4 |

Die Breitensuche muss jeden erreichbaren Zustand des jeweiligen endlichen
Modells prüfen. Die Tests verlangen bei jeder Fehlervariante die erwartete
Regelverletzung und prüfen den kürzesten Gegenbeispielpfad. Die beiden
Modelle laufen getrennt. Ihre Zustandszahlen beschreiben keine gemeinsame
Suche über alle denkbaren Dienstabläufe.

- **Annahme.** Die Platzanfrage 21 kann noch auf die Messung warten. Erst der dauerhafte Eintrag entscheidet, ob 21 oder die Sperre 27 gewinnt. Eine unbekannte Kennung bei 20 reicht für einen Ersatzstart nicht aus.
- **Wiederanlauf.** Ein vor dem Neustart bewilligter Schritt 23 kann bereits gerechnet haben. Selbst wenn der Prozessbaum inzwischen beendet ist, bleibt der Ausgang ohne belegten Abschluss 26 unbekannt. Die Freigabe des Platzes und das Ergebnis sind getrennte Aussagen.
- **Startbestätigung.** Lehnt der Dienst 24 wegen eines fehlenden Messwerts ab, bleibt das Fenster offen. Ohne erfolgreiche 24 kann 25 den Schritt nicht schließen. Für den Abbruch gilt nach nachgewiesenem Stillstand 26 mit der Ursprungssitzung.

### Prozessende während eines Schritts

Die Gegenprobe am Dienst prüft alle drei Fälle in Schritt 1 und 2. Für
Schritt 2 durchläuft sie zuerst 23, 24 und 25 mit Schritt 1 und demselben
Prozess. Nach dem Prozessende muss 20 die jeweilige Schrittnummer behalten.

Der kürzeste Fall ist `21 → 22 → 23(1) → Prozessende`. Sobald der Dienst den
leeren Prozessbaum bestätigt, schließt er das Rechenfenster. Bei noch offener
Leitung hält er den Speicherplatz mit PID 0 reserviert. Die Auftragskennung
und die bewilligte Schrittnummer bleiben erhalten. Für beide Schritte prüft
das Modell die Auskunft von 20 nach dem Abgleich.

| Stand beim Prozessende | Auftragsstatus | Ressourcen frei | Ergebnis verfügbar |
|---|---|---|---|
| Nach 23, ohne 24 oder nach abgewiesener 24 | wartet | nein | nein |
| Nach erfolgreicher 24 | unbekannt | nein | unbekannt |

In beiden Fällen darf der Client den Schritt weder erneut starten noch mit 25
beenden. Der belegte Abschluss 26 auf der ursprünglichen Leitung gibt jetzt
auch den Platz frei. Bei einem Neustart ohne Abschluss bleibt der Ausgang
unbekannt.

### Zwei Clients mit derselben Modellkennung

Vor der ersten Zusage (Schritt 0) kann ein Client mit 26 abbrechen oder
sein Prozess kann enden. Das Modell prüft beides vor der ersten Anfrage
und nach einer abgewiesenen 23. In beiden Richtungen muss der Zustand
des anderen Clients einschließlich seines Fensters unverändert bleiben.
Das Modell beendet die Betrachtung des Prozesses bei leerem Baum und
modelliert keine erneute Anmeldung.

Beide Clients haben genügend Speicher. Der erste hat das Rechenfenster,
der zweite erhält bei 23 zunächst Code 2. Nach 25, nach gültiger 26 auf
der aktiven Leitung oder nach bestätigtem Prozessende kann der zweite
Client denselben Schritt erneut anfragen. Das Modell prüft beide Richtungen.
Eine gültige 26 schließt das Fenster auch bei noch lebendem Prozess.
Sein Speicherplatz bleibt dann belegt.

Weder Fristablauf noch Leitungsabbruch allein öffnen das Fenster für den
zweiten Client. Nach Leitungsverlust belegt eine nachgereichte 26 mit der
Ursprungskennung den Ausgang. Das Fenster bleibt bis zum bestätigten
Prozessende gesperrt. Eine falsche Ursprungskennung wird abgewiesen.

## Grenzen

Das erste Modell fasst verbindliche Absagen zusammen und lässt wirkungslose
Wiederholungen aus. Eine falsche Erfolgsantwort ohne Zustandsänderung kann
die Suche daher übersehen. Die Gegenproben prüfen die Antwortcodes direkt
am Dienst, etwa bei einer erneuten 23 oder einer 26 mit falscher Sitzung.
Der Client behandelt eine erfolglose 24 als Anlass zum
Anhalten. Das Modell berücksichtigt auch, dass eine spätere 24 bei wieder
gültigen Sensorwerten technisch möglich ist. Im zweiten Modell sind die
erfolgreichen Meldungen 23 und 24 zusammengefasst. Beide Clients haben
ausreichend Zeitbudget, jeder benötigt genau einen Schritt.

Die Gegenproben steuern die Reihenfolge von Messung und Sperre, einen
Sensorausfall, das Ende eines Hilfsprozesses und die Übergabe zwischen zwei
Clients am gebauten Blood-Dienst. Sie prüfen 26 vor und nach erfolgreicher 24.
Sie prüfen ausgewählte Abläufe aus den Modellen. Die vollständige Suche
gilt nur für die Modelle. Sie setzt kooperierende Clients und intakte
Betriebsbücher voraus. Treiber, echte GPU-Arbeit, beliebige Prozessbäume,
Transportfehler und vollständige zeitliche Garantien bleiben außerhalb des
Nachweises. Maßgeblich ist der [TENTAKEL-Vertrag](../../TENTAKEL.md).
