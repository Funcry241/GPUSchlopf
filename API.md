# GpuSchlopf r24 · Integration mit dem Blood-Dienst

Für neue Aufträge mit eigenem Modellprozess gilt **TENTAKEL 1.1.0**.
Dieser Vertrag bündelt die aktuellen Wege. Die verlinkten Tabellen in
[TENTAKEL.md](TENTAKEL.md) gehören dazu. [DIENST.md](DIENST.md) enthält
auch historische Stände. Insbesondere sind Papierlauf und Protokolle 1 und 2
keine Einbauvorlage. Die [Ein-Patch-Regel](KODEX.md#eine-integration-genau-ein-patch-je-hauptprogramm)
gilt vor der ersten Änderung im Hauptprogramm.

| Zweck | Einstieg im Rust-Client | Verantwortung des Hauptprogramms |
|---|---|---|
| Nur Zustand anzeigen | [tentakel::status_v1 oder Statusleitung](src/tentakel.rs), Transport 5 | Status je Anlass lesen, Alter und Generation prüfen |
| Modellprozess mit wiederauffindbarem Auftrag | [tentakel::Leitung](src/tentakel.rs), Transport 5 | Auftrag und Sitzung sichern, Gerät prüfen, Prozess führen, Ergebnis sichern |
| Bestehender getrennter Modellserver ohne Auftragsbuch | [leitung::Platz](src/leitung.rs), Protokoll 4 | Server und alle Kinder beenden, Schritte abrechnen |
| Eigene GPU-Allokation im aufrufenden Prozess | [Client und Job](src/lib.rs), Protokoll 3 | Sperre halten, Speicher selbst belegen und freigeben |

## Betrieb und gemeinsame Grenzen

Windows x64, lokales Benutzerprofil, NVIDIA-Treiber mit NVML. [Einrichtung](README.md)
und [Bau mit Blood 0.0.26](blood/README.md) sind getrennt von der optionalen
Rust-Bibliothek. Für die Beispiele Rust Stable MSVC mit Cargo.lock verwenden.
Genau eine Instanz unter demselben Benutzer betreiben. Der Dienst wählt und
bucht Ressourcen. Er startet keine Inferenz und besitzt weder Eingaben noch Ergebnisse.

`home()?` liefert unter Windows `%LOCALAPPDATA%\.gpuschlopf`. Die Datei
`adresse` enthält den lokalen Pipe-Namen `gpuschlopf-` mit Dezimalziffern.
Nur kooperierende Programme im selben Vertrauensbereich zulassen. IDs ersetzen
keine Zugriffskontrolle. Nachrichten bestehen aus acht u64 little endian,
64 Byte, ungenutzte Anforderungswörter null. Wort 0 ist die Operation,
in Antworten der Status. Nur ein Austausch je Leitung gleichzeitig. Version
beim Gruß prüfen, niemals automatisch das Protokoll wechseln.

Speicher in MiB, Zeiten in ms, soweit ausdrücklich anders angegeben.
PCI 0 erlaubt bei der Auswahl eine freie Wahl. Die stabile Modellkennung
projektübergreifend gleich bilden. `leitung::kennung` nimmt die ersten 16
Hexziffern eines vollständigen SHA-256, optional mit Präfix `sha256:`,
und verwirft den Wert 0. Modellnamen können sich ändern.

Karten und Projekte teilen für ein Modell 180 s Grundbudget in gleitenden
600 s, mit Zusatzzeit höchstens 360 s insgesamt. Ein Schritt dauert höchstens
180 s. Die tatsächlich gewährte Zeit mit einer monotonen Uhr einhalten und
genug Zeit zum Stoppen lassen. Eine Zusage reserviert vorab, ein Verbindungsfehler
schenkt keine Zeit zurück. Bei Konkurrenz keine feste Reihenfolge voraussetzen.
Bedarf bei regulärer Gelegenheit erneuern, ohne Warteschleife. Reserven betragen
256 MiB oder 1024 MiB bei aktiver oder unbekannter Anzeige.

## TENTAKEL und Wiederanlauf

1. [Gruß und Versionsantwort](TENTAKEL.md#umstieg-für-maus) exakt prüfen.
   Positive Client- und Auftrags-ID dauerhaft eindeutig wählen und mit der
   ursprünglichen Arbeitssitzung vor dem Senden sichern.
2. **20** liest allgemein oder gezielt. Nur 20 ist auf der Statusleitung erlaubt.
   [Zustand, Freigabe und Ergebnis](TENTAKEL.md#antwort-auf-20) getrennt
   behandeln. Nach 5000 ms verfällt der Status. Eine grüne Anzeige erlaubt keinen Start.
3. **21** fordert einen Platz mit bis zu drei Größen an. Nur Erfolg erlaubt
   die Nutzung. Nach endgültiger Platzabsage die Kennung nicht wiederverwenden.
   PCI und vollständige UUID wie in der [Geräteprüfung](TENTAKEL.md)
   gegen das tatsächlich gewählte Gerät prüfen. **22** meldet die eigene PID
   vor dem Laden und vor dem Start von Kindern.
4. **23** bucht einen Schritt ab 1 lückenlos. Nur bei bewilligter Zeit starten.
   **24** bestätigt den tatsächlichen Start, **25** den Stillstand. Vor dem
   nächsten Schritt wieder 23. Nur definitiv abgelehnte Zeitanfragen nach
   der Wartezeit mit derselben Schrittnummer erneut stellen.
5. **26** beendet die Arbeit mit der Ursprungssitzung, auch bei offenem Fenster.
   Ausgang 0 bedeutet Abbruch, 1 beendet ohne Ergebnis, 2 lokal gesichertes
   Ergebnis. Nach Leitungsverlust gezielt nachlesen und nur einen belegten
   Abschluss mit der ursprünglichen Zuordnung nachmelden. **27** sperrt eine
   unbekannte Kennung dauerhaft und ist keine Leseoperation.

[Alle Rahmen und Codes 0–5](TENTAKEL.md#nachrichten) sowie die
[Temperaturgrenzen](TENTAKEL.md#zeitbudget-und-temperatur-ab-r22) gelten
auch beim Wiederanlauf. Start bis 60 °C, bei 61–69 °C nur bereits laufende
Arbeit fortführen. Ab 70 °C, ohne gültige Temperatur oder eindeutige Bindung
kontrolliert stoppen. Nach Sperre nur mit Ausgang 0 abschließen. Der Client
überwacht selbst. Bei Mindestzeit bis 20 s beträgt die Zusage höchstens 20 s.

Der Rust-Adapter begrenzt einen Austausch auf drei Sekunden. Beim einmaligen
Statusabruf schließt das den Aufbau ein. Bei Timeout, Formatfehler oder
Generationswechsel alte Antworten verwerfen. Unklare Arbeit sofort sperren,
über eine neue Leitung mit 20 klären. Niemals einen möglicherweise angenommenen
Schritt wiederholen. Auch ein leerer Prozessbaum beweist kein Ergebnis.
Bei unklarem Ausgang oder ungeklärter Freigabe bleibt ein Ersatzstart gesperrt.

## Protokoll 4 für bestehende Verbraucher

Gruß `[0,4,0,0,0,0,0,0]`, Antwort `[0,4,Generation,Sitzung,0,0,0,0]`.
`Platz::anfragen` erwartet als Basis **%LOCALAPPDATA%**, hängt also
`.gpuschlopf` selbst an. `anfragen_fuer` ergänzt Modell und Projekt,
`anfragen_mit_takt` den Abstand bis zur nächsten regulären Anfrage.
`ueber` nimmt eine bereits geöffnete Leitung für denselben Austausch.

| Aufruf | Wörter nach der Operation | Erfolg ab Wort 1 |
|---|---|---|
| 10 Platz | PCI, bis zu drei Größen, Modell, Projekt, Takt | PCI, MiB, Index ab 0, UUID hoch und tief, zuvor freie MiB |
| 11 besitzer | PID des eigenen Servers vor dem Laden | Prozessstartzeit |
| 12 rechnen | Modell, Wunsch, positive Mindestzeit bis min(Wunsch, 180000) | gewährte Dauer, internes Ende |
| 13 fertig | keine, erst nach Stillstand | verbuchte Dauer |

Takt 0 oder 1–300000 ms mit Modell und Projekt ungleich null. 14 ist intern.
Vor jedem Schritt 12, danach 13. Bei bekannter Temperatur und einer Mindestzeit
bis 20 s sind die Pakete auf 20 s begrenzt. Ohne Temperatur nur Grundbudget.
1 bedeutet ungültig, 2 belegt, 3 Pause mit Wartezeit, 4 Vorrang oder Kühlung.
Bei Pause oder Vorrang Server und Runner beenden und trennen. Nach 11 bleibt
der Platz bis zum belegten Baumende gesperrt. Kein weiterer Schritt bei Verlust.
Die Bibliothek wartet bei besetzter Pipe bis 200 ms, je Antwort bis drei Sekunden.
Nur `Fehlt` vor Beginn erlaubt einen vorgesehenen eigenständigen Betrieb.
`Belegt`, `Ungueltig` und `Verloren` erteilen keine Erlaubnis.

## Protokoll 3 im belegenden Prozess

`Client::connect(&home()?)` verwendet denselben Gruß wie Protokoll 4 mit
Version 3. Pro Verbindung höchstens eine Zusage. Die Aufrufe sind synchron
ohne die Dreisekundenfrist von TENTAKEL. Die Bibliothek hält die Sperre von
`client-<Sitzung>`. Bei unklarer Zusage bleibt sie bis zum Prozessende bestehen.

| Nr. | Aufruf und Bedeutung |
|---|---|
| 1 | refresh fordert eine Messung an. snapshot liest lokal maximal zehn Karten aus dem Lagebild, Zeit und Anzahl, danach PCI, Gesamt- und freie MiB, Last in Prozent (101 unbekannt), Anzeige, vorgemerkte MiB. Bei instabilem Bild ist das Ergebnis None. |
| 2 | request(Job) sendet PCI, MiB, Modell, verfügbares Prozessbudget in MiB, Dauer 1–180000, interaktiv 0/1 und Stapelwort. Größe positiv und höchstens Prozessbudget. reserve nimmt 1000 ms. batch teilt eine Zusage unter 1–65535 Aufgaben. external setzt Bit 63 für fremden Besitz, bei Abbruch ohne automatische Entsperrung. |
| 3 | occupied erst nach vollständiger Allokation innerhalb der Frist. Die Messung muss den Verbrauch bestätigen. |
| 4, 7 | warm beendet die Rechnung bei gehaltenem Speicher. resume sendet die neue Dauer in Wort 5. Erst nach Bestätigung fortsetzen. Bei Pause entladen und freigeben. |
| 5 | release nach tatsächlicher Speicherfreigabe. finish meldet zusätzlich die Dauer in Mikrosekunden in Wort 5. |
| 6 | cancel nimmt den wartenden Bedarf zurück, gibt keinen belegten Speicher frei. |
| 8, 9 | ram_ready meldet MiB in Wort 2 und Modell in Wort 3, 0 MiB meldet ab. ram_mib liest die größte Meldung zum Modell, ohne Reservierung. |
| 15 | bilanz liest für eine PCI-Kennung Zusagen, Wechsel, Zahl und Summe der Lastwerte und zusätzliche ms seit Dienststart. |
| 16 | Optionale Modelldiagnose ab der Erweiterung aus #25. Erfolge 10–13, Ablehnungszahl, letzter abgelehnter Aufruf und Grund. Bei Ablehnung der Abfrage keine Diagnose verfügbar. |

Bei 2 liefert Erfolg PCI, MiB, Modell, exklusive Unix-Endzeit in ms, Anzahl,
Laufzeitschätzung in µs (0 unbekannt) und Buchungsaufwand in ns. Status 1
lehnt ab, 2 wartet bis zur Erneuerung oder zum Abbruch, 3 verlangt Pause.
Bei Verbindungsverlust das Lagebild verwerfen. Kein automatischer Neuversuch
bei unklarer Buchung. Eine aktive Allokation vor dem Ende selbst abbauen.

## Probelauf und Abnahme

Im Repository unter Windows nach [Einrichtung der Werkzeuge](blood/README.md)
in PowerShell ausführen. Die folgenden Befehle brauchen keinen laufenden
Produktivdienst. Die Gegenproben verwenden simulierte Geräte.

~~~powershell
New-Item -ItemType Directory -Force target/blood | Out-Null
cd blood
blood check
blood test
blood build gpuschlopf.probe.main -o ../target/blood/probe.exe
cd ..
cargo run --locked --example tentakel
cargo test --locked --lib
cargo test --locked --test buch --test platz --test dienst --test baum --test tentakel
~~~

Bei laufendem Dienst liest `cargo run --locked --example statusleitung -- 7 allgemein 1006`
mit Beispielkennungen. Für den eigenen Nachweis echte IDs einsetzen.
Die [Gegenproben](tests/blood/README.md) prüfen unter anderem Prozessende im
Schritt und Übergabe mit 26. Sie ersetzen keinen Lauf mit realer GPU und Ollama.

| Client / Dienst | Erwartung im Versionsversuch mit Transport 5 |
|---|---|
| 1.0 / nur 1.0 | alter Arbeitsgruß funktioniert |
| 1.0 / r24 | alter Arbeitsgruß funktioniert weiterhin |
| 1.1 / nur 1.0 | Gruß scheitert, keine Arbeit und kein automatisches Downgrade |
| 1.1 / r24 | Arbeitsleitung und getrennte Leseleitung funktionieren |

Vor dem Integrationspatch lässt ein unabhängiger Verbraucher den Ablauf allein
nach dieser Dokumentation laufen. Protokollieren, welche Versionen, Hardware,
Kennungen und Ergebnisse geprüft wurden. Mit und ohne Dienst, beim Abbruch vor
und nach Bestätigung, bei Konkurrenz, während der Rechnung und nach Neustart
prüfen. Kein Doppelstart, keine vorzeitige Freigabe und keine erfundene
Ergebnisbestätigung. Bei fehlendem Nachweis bleibt die Abnahme offen.

Vor Wechsel oder Rückbau neue Arbeit sperren, laufende Prozesse kontrolliert
beenden und alle Aufträge klären. Den vollständigen Datenbestand im Stillstand
sichern. [Wiederanlauf](TENTAKEL.md#wiederanlauf-und-daten) und
[Rückkehrgrenzen](README.md#wechsel-und-rückkehr) beachten. r21 kann neuere
T-Buchungen nicht lesen. Keine Einzeldateien löschen oder alte Sicherungen
über neue Buchungen spielen. Nach Rücknahme des einen Integrationspatches
den eigenständigen Betrieb des Hauptprogramms erneut nachweisen.
