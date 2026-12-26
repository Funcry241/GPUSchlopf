# Projektkodex

- Hardware zur Laufzeit erkennen. Keine Entscheidungen anhand fest hinterlegter Modellnamen.
- Unbekannte Messwerte sichtbar lassen. Jede Karte und ihren Speicher getrennt behandeln.
- Rechenzeit vom Auftrag bis zum nutzbaren Ergebnis messen, einschließlich Wartezeit und Datentransfer.
- Ohne Arbeit keine periodischen Modellstarts. Aufrufende Programme sollen bei Ausfall lokal weiterarbeiten können.
- Lokale Messdaten, Modellgewichte und Zugangsdaten bleiben außerhalb des Repositorys.
- Tests nach fachlichem Verhalten bündeln und Fehlerfälle bei Vereinfachungen erhalten.
- Änderungen an Verhalten und Bedienung dokumentieren. Vor Freigabe Formatierung, Clippy, Tests und Windows-Build prüfen.
- Pro Revision Versionsangabe, Anleitung und Namen des Windows-Artefakts gemeinsam aktualisieren.

## Fachneutralität

GPUSchlopf verwaltet ausschließlich Rechenressourcen. Das aufrufende Programm
bestimmt den fachlichen Zweck, verarbeitet die Inhalte und bewertet das Ergebnis.

- Die Schnittstelle nimmt nur technische Angaben entgegen, etwa Speicherbedarf,
  Zeitbedarf, Priorität und technische Kennungen. Fachliche Eingaben und
  Ergebnisse bleiben im aufrufenden Programm und gehören auch nicht ins Protokoll.
- GPUSchlopf trifft Entscheidungen allein anhand technischer Anforderungen und
  des Ressourcenzustands. Es leitet aus Programm- oder Modellnamen keine
  fachlichen Sonderregeln ab.
- Prüfkriterium für jede Erweiterung: Ändert sich bei gleichen technischen
  Angaben und gleichem Systemzustand nur der fachliche Zweck eines Auftrags,
  muss die Ressourcenentscheidung gleich bleiben.

## Drei Kernfehler und verbindliche Grundsätze

Diese Regeln gelten für jeden weiteren Ausbau, unabhängig von der Architektur.

### 1. Fehlende Eigenständigkeit

**Grundsatz.** Die Anbindung bleibt optional und klar begrenzt. Vorab festhalten,
welche Änderungen das aufrufende Programm braucht. Entstehen weitere Abhängigkeiten,
den Ausbau anhalten und den Umfang neu bewerten. Ablauf, Fristen und Fehlerbehandlung
des Hauptprogramms bleiben in dessen Verantwortung.

**Prüfung.** Das Hauptprogramm muss denselben repräsentativen Auftrag ohne
GPUSchlopf, mit GPUSchlopf und bei einem Ausfall während der Arbeit korrekt
abschließen. Bei unklarer Ressourcenbelegung bleibt ein Ersatzstart gesperrt,
bis die Freigabe geklärt ist. Nach Entfernen der Anbindung müssen die bisherigen
Funktionstests des Hauptprogramms unverändert bestehen.

### 2. Unbeherrschbare Betriebskomplexität

**Grundsatz.** Installation, Start, Aktualisierung und Wiederherstellung müssen
für den Anwender überschaubar bleiben. Kein zusätzlicher manueller Dienststart,
kein separat zu bedienender Updateweg und keine Folge von Hilfsskripten im
Regelbetrieb. Aufwand für Testaufbauten und laufenden Betrieb getrennt bewerten.

**Prüfung.** Bei einer Aktualisierung die bisherige und die neue Version beider
Komponenten in allen vier Kombinationen prüfen. Ein repräsentativer Auftrag muss
jeweils ohne manuellen Eingriff am anderen Programm gelingen. Auch die Rückkehr
zur vorherigen Version darf keinen gemeinsamen Umbau erfordern.

### 3. Fehlende Nutzenprüfung vor dem Ausbau

**Grundsatz.** Vor der Implementierung den Engpass am Zielrechner ohne
GPUSchlopf messen. Arbeitslast, Messgröße, Mindestgewinn und Abbruchkriterium
vorab festlegen. Bleibt schon der maximal mögliche Gewinn unter der Schwelle,
endet der Versuch vor dem Bau.

**Prüfung.** Vor dem Ausbau dieselbe Arbeit auf echter Hardware wiederholt
mit und ohne GPUSchlopf vergleichen. Das Hauptprogramm bewertet die nutzbaren
Ergebnisse. Wartezeiten, Laden, Übertragung und Fehler zählen mit. Einzelmessungen
und Simulationen allein genügen nicht. Nur bei gleicher Ergebnisqualität,
eingehaltenen Schutzgrenzen und reproduzierbar erreichtem Mindestgewinn weiterbauen.

## Leistung ab der ersten Implementierung · ab r2

Korrektheit und Leistung sind gleichwertige Abnahmekriterien. Bereits der erste
Entwurf einer leistungsrelevanten Funktion braucht einen reproduzierbaren Test
mit realistischem Datenumfang, einer Referenz und überprüftem Ergebnis.

1. Algorithmus und Datenlayout zuerst prüfen. Kopien, Allokationen, Synchronisation
   und CPU/GPU-Transfers minimieren. Unabhängige Arbeit parallelisieren, sofern
   Wartezeit und Verwaltungsaufwand zusammen sinken. Ereignisse statt Polling.
2. Pro Revision Laufzeit und Streuung gegen eine benannte Referenz vergleichen.
   Mikrotests und vollständige Aufträge getrennt ausweisen. Speichermaximum,
   Startkosten und Leerlauf einbeziehen. Hardware, Compiler, Optionen, Messumfang
   und Grenzen der Aussage dokumentieren. Rückschritte untersuchen und offenlegen.
   Bei neuen Bestwerten die Referenz nach reproduzierbarer Gegenprobe nachziehen.
3. Compiler ab dem ersten Build mitprüfen. Portabel mit Optimierungsstufe 3 bauen.
   Fat LTO, eine Codegen-Einheit und Abbruch bei Panic als Paket gegen Release
   messen. Abort beendet den Prozess ohne Stack-Unwinding. Vor einem dauerhaften
   Dienst oder einer Bibliothek die Fehlerisolation erneut bewerten.
4. Native CPU-Optimierung nur auf dem Zielrechner. PGO nur mit erfolgreichen,
   repräsentativen Arbeitslasten trainieren und mit separaten Läufen prüfen.
   SIMD und automatische Vektorisierung dort prüfen, wo Datenparallelität vorliegt.
   Spezialisierte Pfade brauchen eine portable Alternative und Ergebnisgleichheit.
5. Rust bleibt die Grundlage. Messbare Grenzen von Rust, Bibliotheken, Treibern
   oder externen Prozessen benennen. Andere Sprachen oder native Bibliotheken vor
   dem Einsatz gemeinsam bewerten. CUDA und PTX bleiben vorerst außen vor.
6. Bei Konkurrenz je Modell drei Minuten je gleitenden zehn Minuten.
   Auf freier Karte sind weitere Pakete bis 20 s erlaubt. Jede Sekunde zählt.
   Ab 70 °C am Paketwechsel pausieren. Ohne Temperatur keine Zusatzzeit. Ohne Auftrag schlafen die
   Modelle. Speicher bei Bedarf freigeben. Bereitschaft und Entladen anhand von
   Energiebedarf und Wiederanlaufkosten vergleichen.

## Direkte Messung ab r3

- Der reguläre Betrieb fragt Treiber direkt ab. Keine Hilfsprozesse,
  keine Hintergrundmessung und kein paralleler Referenzlauf.
- Dauer unmittelbar aus einer monotonen Uhr ableiten. Zeitgewinn und
  Zeitverlust nur mit passender lokaler Referenz und gleicher Messgrenze ausweisen.
- Den Aufwand der Anzeige selbst mitmessen. Messungen mit simulierten
  Geräten, fehlendem Treiber und echter Hardware getrennt kennzeichnen.

## r4 · eine lokale Betriebsart

- Der optimierte Build entsteht auf dem Zielrechner. GitHub prüft den
  Quellstand und veröffentlicht ab r4 keine EXE. Keine routinemäßigen
  PGO- oder Variantenbauten in der CI.
- Eine Sitzung behält die Gerätedaten und liest Sensoren auf Anforderung.
  Keine zyklischen Starts. Fehler eines Sensors dürfen keine erfundenen
  Nullwerte erzeugen. Windows- und NVML-Aufrufe bleiben in eigenen Modulen.
- Ersten Start, weitere Starts, frische Folgeabfragen und Cache-Treffer
  getrennt beurteilen. Vergleichswerte brauchen dieselbe Ausgabeart.
  Normalbetrieb und Prüfwerkzeug teilen keine Referenzdatei.
- Der lokale Prozess verwaltet ausschließlich logische Vormerkungen.
  Bei Prozessabbruch verfallen diese. Vor produktiver Arbeit über
  Prozessgrenzen sind Absturz, Wiederverbindung und Besitz neu zu prüfen.

## r5 bis r10 · Eigentum und Messgrenzen

- Die Regel zum Verfall lokaler Vormerkungen in r4 gilt ausschließlich für die manuelle Diagnose. Im Dienst bleiben unklare Zusagen gesperrt. Nach Prozessfehlern gilt die vorsichtige Wiederaufnahme aus DIENST.md. panic abort bleibt wegen der isolierten Prozessgrenze bestehen. Ein automatischer Neustart ist nicht eingerichtet.
- Nur kooperierende Projekte können Zusagen einhalten. Projekte prüfen ihre eigenen Prozessbudgets und Haltepunkte. Die Rechenarbeit bleibt im Projekt.
- Keine periodischen Wecksignale im Leerlauf. Modellzeit, VRAM und gemessene Arbeit getrennt führen. Leistungsziele nur mit benanntem Messumfang und Rechner beurteilen. Windows-CI prüft die Funktion mit simulierten Karten. Der Zielrechner entscheidet über Laufzeit und Energiebedarf.

## r14 · Konkurrenz

- Bei Dauerlast bis zur geleisteten Arbeit beider Projekte prüfen. Eine Platzvergabe allein genügt nicht. Für dieselbe simulierte Stunde je Projekt Arbeit, Ladezeit insgesamt und Leerlauf getrennt ausweisen.
- Die Warteliste überlebt abgelehnte Einzelverbindungen für eine begrenzte Zeit. Haltezeit gewährt keine zusätzliche Modellzeit unter Konkurrenz.
- Nachweis für Rechnerneustart und Dienstneustart trennen. Im Zweifel die Belegung halten. Keine Freigabe allein wegen abgelaufener Zeit.
