# GpuSchlopf r21

Der Dienst, die Anzeige und die Statusabfragen sind in Blood geschrieben. Aufbau, Einrichtung und Prüfung stehen in [blood/README.md](blood/README.md). Rust-Projekte binden weiterhin die Bibliothek aus `src/` ein, Schnittstelle und Datenbestand sind unverändert.

## Einrichten und starten

`Dienst starten.cmd` doppelt anklicken. Ohne geklontes Repository genügt [GpuSchlopf-starten.cmd](https://github.com/Funcry241/GpuSchlopf/releases/latest/download/GpuSchlopf-starten.cmd). Blood, LLVM, Build Tools und Rust sind dafür nicht nötig.

Der Doppelklick lädt das fertige Programm von GitHub nach `%LOCALAPPDATA%\Programs\GpuSchlopf` und prüft die Summe. Er löst einen laufenden Konsolendienst oder den bisherigen Tray ab, sobald kein Modell mehr eine Zusage oder einen Platz hält. Danach erscheint die [Krake neben der Uhr](Tray/README.md). Sie startet mit Windows und sieht dabei einmal nach einer neuen Fassung. Die Betriebsdaten unter `%LOCALAPPDATA%\.gpuschlopf` bleiben unverändert.

[TENTAKEL 1.1](TENTAKEL.md) ergänzt Transport 5 um eine reine Statusleitung. Die bisherigen Wege 3 und 4 bleiben erhalten. Die r21-Konsolenversion bestand den Windows-Selbsttest und meldete auf dem Zielrechner eine betriebsbereite GPU. Die Anmeldung mit Autostart und die echte Modellberechnung bleiben auf dem Zielrechner zu prüfen.

r21 ist der eingefrorene Quellstand für TENTAKEL 1.1.0. Der Vertrag in TENTAKEL.md, die Beispielantworten und die Tests bilden die Referenz. Änderungen am Dienst erfordern einen neuen, getrennt geprüften Stand. Aktualisierungen kommen nur nach grünen Tests auf main. Meldet sich eine neue Fassung nicht, stellt die Einrichtung die vorherige wieder her. Vor der produktiven Nutzung müssen echte GPU-Arbeit einschließlich Fehlerbehandlung und Konkurrenz auf dem Zielrechner geprüft sein.

Seit r19 schreibt GpuSchlopf pro vollständig gemeldetem Schritt einen dauerhaften Eintrag ins TENTAKEL-Auftragsbuch. Die Zeit- und Platzbuchung bleibt getrennt. Siehe TENTAKEL.md für das Wiederanlaufverhalten.

Der [optionale Prüfstand für TENTAKEL](tests/blood/README.md) untersucht verspätete Antworten, Neustarts und konkurrierende Rechenfenster.

Der historische Papierlauf für PR 799 ist keine aktuelle Einbauanweisung. Kein Start von DepotSchlopf für die Schnittstellenprüfung erforderlich.

## Kartenbilanz ab r14

Bei laufendem Dienst `Bilanz anzeigen.cmd` öffnen.

Je PCI-Karte erscheinen die mittlere Last der bisherigen gültigen Stichproben, Anzahl der Werte, Rechenzusagen, Wechsel der Modellkennung und die zugesagte Zusatzzeit. Ohne neue Arbeit entsteht kein Messtakt. Der Mittelwert beschreibt die erfassten Zeitpunkte. Die tatsächliche Ladezeit kann nur das Modellprojekt liefern.

Der [Vertrag für r14](DIENST.md#r14) beschreibt die Reihenfolge bei Konkurrenz und die Wiederaufnahme nach einem Windows-Neustart. Vor dem Update laufende Modellprozesse regulär beenden. Die alte Leitung bleibt verwendbar. Für getrennte Wartende die neue Leitung mit stabilen Kennungen verwenden.

## Selbst bauen

Im geklonten Repository unter Windows mit eingerichtetem [Blood](blood/README.md) einmal lokal bauen und prüfen. Die Probe braucht zusätzlich Rust Stable.

~~~powershell
git pull --ff-only
.\tools.cmd pruefung
~~~

Die Probe startet eigene kurzlebige Testprozesse mit getrenntem Speicherbuch. Sie prüft Zusagen, einen Neustart des Dienstes und den Abbruch eines Clients. Sie lädt keine Modelle. Für die Nutzung anschließend die lokale Instanz starten.

~~~powershell
.\target\release\gpuschlopf.exe --dienst
~~~

Der Benutzerprozess bleibt bis Strg+C aktiv. Ein Projekt kann ihn auch selbst starten, die Rückgabewerte stehen in [DIENST.md](DIENST.md). [Schnittstelle und Modellbudget](DIENST.md). Projekte können die Bibliothek über einen lokalen Cargo-Pfad einbinden. Der Dienst arbeitet nur für verbundene Projekte. Bestehende GPU-Anwendungen laufen unverändert weiter.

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

GitHub führt die Prüfung in einem temporären Verzeichnis aus und stellt nach
grünen Tests auf main das fertige Paket als Release bereit.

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
