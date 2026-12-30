# GpuSchlopf r24

Der [Blood-Dienst](blood/README.md) übernimmt die Regeln der lokalen Stände r22 bis r24. Der Rust-Client spricht weiterhin [TENTAKEL 1.1.0](TENTAKEL.md) über Transport 5. Auch Protokolle 3 und 4 bleiben verfügbar.

- Ein Modell erhält in zehn gleitenden Minuten 180 Sekunden, auf einer freien, ausreichend kühlen Karte über TENTAKEL insgesamt bis zu 360 Sekunden. Jede Buchung zählt auch bei späterer Konkurrenz.
- Neue Plätze und Schritte benötigen höchstens 60 °C. Ab 70 °C oder bei Verlust des Messwerts sperrt die nächste Messung das offene Fenster. Der Client muss die Arbeit selbst überwachen und kontrolliert abbrechen.
- Endet der Prozessbaum vor der Leitung, prüft der Dienst ihn beim Trennen erneut. Ein freier Platz und der belegte Ausgang eines Auftrags bleiben zwei getrennte Aussagen.

## Wechsel und Rückkehr

Vor dem Wechsel alle Aufträge klären, Modellprozesse und Dienst regulär beenden und das **gesamte** Betriebsverzeichnis im Stillstand sichern. r24 liest alte Buchungen und die neuen T-Einträge aus r22 bis r24. Nach einer T-Buchung kann r21 das Zeitbuch nicht mehr öffnen. Keine Einzeldateien löschen oder zurücksetzen. Für die Rückkehr einen kompatiblen Dienst verwenden. Ein alter Sicherungsstand kann neuere Zusagen verlieren.

Der [Tray 1.0](Tray/README.md) aus dem Repository verwendet weiterhin Rust r21. Ihn nicht auf einen neueren gemeinsamen Datenbestand ansetzen. Die Umstellung des Windows-Hosts erfolgt separat. Die Konsolenversion wird mit `Dienst starten.cmd` aus den Quellen gebaut. Niemals einen zweiten Dienst parallel starten.

Der [Prüfstand für TENTAKEL](tests/blood/README.md) untersucht verspätete Antworten, Neustarts, Prozessende und die Übergabe eines Rechenfensters an einen zweiten Client. Die beiden Modelle lassen sich getrennt vom Dienst ausführen. Die Tests verwenden simulierte Karten. Vor dem Einsatz sind echte GPU-Arbeit, Ollama und Dauerbetrieb auf dem Zielrechner zu prüfen.

Der historische Papierlauf für PR 799 ist keine aktuelle Einbauanweisung. Kein Start von DepotSchlopf für die Schnittstellenprüfung erforderlich.

## Kartenbilanz ab r14

Bei laufendem Dienst in einer zweiten Konsole einmal ausführen.

    .\target\release\gpuschlopf.exe --bilanz

Je PCI-Karte erscheinen die mittlere Last der bisherigen gültigen Stichproben, Anzahl der Werte, Rechenzusagen, Wechsel der Modellkennung und die zugesagte Zusatzzeit. Ohne neue Arbeit entsteht kein Messtakt. Der Mittelwert beschreibt die erfassten Zeitpunkte. Die tatsächliche Ladezeit kann nur das Modellprojekt liefern.

Der [Vertrag für r14](DIENST.md#r14) beschreibt die Reihenfolge bei Konkurrenz und die Wiederaufnahme nach einem Windows-Neustart. Vor dem Update laufende Modellprozesse regulär beenden. Die alte Leitung bleibt verwendbar. Für getrennte Wartende die neue Leitung mit stabilen Kennungen verwenden.

## Lokaler GPU-Dienst

Im geklonten Repository unter Windows mit eingerichtetem [Blood](blood/README.md) einmal lokal bauen und prüfen. Die Probe braucht zusätzlich Rust Stable.

~~~powershell
git pull --ff-only
.\tools.cmd pruefung
~~~

Die Probe startet eigene kurzlebige Testprozesse mit getrenntem Speicherbuch. Sie prüft Zusagen, einen Neustart des Dienstes und den Abbruch eines Clients. Sie lädt keine Modelle. Für die Nutzung anschließend die lokale Instanz starten.

~~~powershell
.\target\release\gpuschlopf.exe --dienst
~~~

Der Benutzerprozess bleibt bis Strg+C aktiv. Keine Installation oder automatische Anmeldung. Ein Projekt kann ihn auch selbst starten, die Rückgabewerte stehen in [DIENST.md](DIENST.md). [Schnittstelle und Modellbudget](DIENST.md). Projekte können die Bibliothek über einen lokalen Cargo-Pfad einbinden. Der Dienst arbeitet nur für verbundene Projekte. Bestehende GPU-Anwendungen laufen unverändert weiter.

## Diagnose ohne Dienst

Lokale Hardwareauskunft mit einer dauerhaft geöffneten NVML-Sitzung.
Der Prozess wartet auf Eingaben. Er installiert keinen Windows-Dienst,
öffnet keinen Netzwerkport und lädt keine Modelle.

## Windows x64

Im geklonten Repository mit eingerichtetem Blood:

~~~powershell
git pull --ff-only
.\tools.cmd
.\target\release\gpuschlopf.exe
~~~

GitHub führt die Prüfung in einem temporären Verzeichnis aus und
veröffentlicht keine Binärpakete.

**Enter** fragt erneut ab. **q** oder das Ende der Eingabe schließt den
Treiberzugang und beendet den Prozess. Ein Snapshot unter 250 ms kann mehrere
Anfragen bedienen. Das Alter steht bei jeder Wiederverwendung dabei. Es gibt
keinen periodischen Abruf. Bei Treiberwechsel oder Gerätetausch neu starten.

### Welche Daten werden gelesen?

- Einmalig CPU-Hersteller und Modell, nutzbare SIMD-Erweiterungen, physische
  Kerne und logische Prozessoren, RAM, Cache, NUMA, Grafikadapter, PCI-Adresse
  und maximale PCIe-Anbindung. Unter Windows x64 summiert das Programm die Cache-Einträge
  je Stufe und gibt die Zahl logischer CPUs je NUMA-Knoten aus. Linux liest
  verfügbare Angaben aus procfs und sysfs, die Cacheangaben beziehen sich auf CPU 0.
- DXGI läuft beim Start möglichst parallel zu NVML. Das lokale Startbudget
  gilt nur für GpuSchlopf und den ersten Adapterknoten. Es ist kein allgemeiner
  Speicherfreibrief. DXGI und NVML können unterschiedliche Geräte listen.
- Laufend auf Anfrage Speicher, Auslastung, Temperatur, Leistung und aktuelle
  PCIe-Verbindung. Ein Strich bezeichnet fehlende Messwerte. Die Lastmessung
  des Treibers hat ein eigenes Zeitfenster. Eine frische Abfrage kann deshalb
  denselben Wert ergeben. NVML ist Teil des NVIDIA-Treibers. CUDA ist nicht nötig.

### Speicher vormerken

Die folgenden Eingaben verwenden beispielhafte Kennungen und MiB. Die PCI-Adresse
muss der Ausgabe entsprechen. Bei einer Vormerkung wird immer frisch abgefragt.

~~~text
reserviere A 00000000:01:00.0 1024 2048
frei A
~~~

Die letzte Zahl ist optional und bezeichnet das vom Aufrufer gemeldete,
bereits um dessen Zusagen bereinigte Restbudget. Die Sitzung verarbeitet
Anfragen seriell und zieht offene Zusagen vom freien Speicher ab. Das ist
konservativ, falls der Treiber eine Zuteilung schon erfasst hat. Die Buchung
allokiert keinen VRAM. Fremde Prozesse sind nicht gebunden. Die Vormerkungen
gelten nur innerhalb einer Instanz und enden bei Freigabe oder Prozessende.
Eine projektübergreifende Verbindung mit mehreren unabhängigen Clients und
die eigentliche Auftragsausführung sind noch offen.

[Projektkodex](KODEX.md)

Für den simulierten Windows-Test liest eine Testkopie der Quellen den Ordner
der NVML-Ersatzbibliothek aus einer eigenen Umgebungsvariable. Der reguläre
Bau bleibt unverändert.

## DepotSchlopf und Ollama ab r12

Der [Vertrag für Protokoll 4](DIENST.md) beschreibt die vier Aufrufe für einen getrennten Modellprozess. Bereits vorhandene Clients mit Protokoll 3 bleiben lauffähig. DepotSchlopf bindet den neuen Weg direkt ein. Das frühere Beispiel papier ist ab r16 entfernt.
