# GPUSchlopf r18

[Probelauf](LIESMICH.txt) · r18 enthält ausschließlich Quellcode, Buildskripte und Dokumentation. Dienst starten.cmd baut vor dem Start lokal im optimierten Release-Profil.

Vor dem Wechsel alle Modellprozesse regulär beenden. [Kühlpause, Zusatzzeit und Wiederanlauf](DIENST.md) beachten.

`Papierlauf.cmd` prüft den vereinbarten DepotSchlopf-Stand für eine einzelne Papieranalyse und zeigt die Kartenbilanz vor und nach dem Test. Einen laufenden r18-Dienst offen lassen. Vorher den bisherigen DepotSchlopf-Dienst regulär schließen. [Voraussetzungen und Auswertung](LIESMICH.txt).

## Ereigniskanal ab r18

Unter Windows handeln neue Clients für Protokoll 3 gemeinsam genutzten Speicher
und zwei Ereignisse mit dem Dienst aus. Dieser Weg ist für wiederholte
Aufträge auf einer offenen Verbindung vorgesehen. Der Aufbau kostet zusätzliche
Zeit und einen wartenden Thread pro Verbindung. Für reine Leser, ältere Partner
und Protokoll 4 bleibt die Pipe bestehen. Siehe [Dienstvertrag](DIENST.md).

## Dauerbetrieb ab r17

Die Bilanz braucht keine Reservierungsdatei. Das Abmelden reiner Leser
verwirft keine gültige Messung mehr. Das gilt auch für eine reine Platzanfrage
ohne Versuch einer Prozessanmeldung. Die logische Vormerkung verschwindet
sofort aus dem Lagebild. Die Altersgrenze bleibt bei 250 ms.
Windows prüft vor jedem Schritt den bei der Anmeldung gesicherten Prozessgriff.
Das Ende aller Kinder bleibt Voraussetzung für eine Freigabe.
Speicher- und Platzbuch werden in 64-KiB-Blöcken eingelesen, das Zeitbuch
zeilenweise. Dateiformate und der Zeitpunkt der Bestätigung bleiben gleich.

`cargo test --release --locked --lib dauerbetrieb -- --ignored --nocapture`
misst 40.000 Paare, 40.000 Warmzyklen und das Wiederöffnen der Bücher.
Die Ausgabe nennt Median und p99 in Nanosekunden und die Öffnungszeit in
Mikrosekunden. Synthetische Zeit und zwei Karten, ohne Treiber und Transport.
Für die Windows-Verbindung gelten die gesonderten Vergleiche unten.

## Kartenbilanz ab r14

Bei laufendem Dienst in einer zweiten Konsole einmal ausführen.

    .\target\release\gpuschlopf.exe --bilanz

Je PCI-Karte erscheinen die mittlere Last der bisherigen gültigen Stichproben, Anzahl der Werte, Rechenzusagen, Wechsel der Modellkennung und die zugesagte Zusatzzeit. Ohne neue Arbeit entsteht kein Messtakt. Der Mittelwert beschreibt die erfassten Zeitpunkte. Die tatsächliche Ladezeit kann nur das Modellprojekt liefern.

Der [Vertrag für r14](DIENST.md#r14) beschreibt die Reihenfolge bei Konkurrenz und die Wiederaufnahme nach einem Windows-Neustart. Vor dem Update laufende Modellprozesse regulär beenden. Die alte Leitung bleibt verwendbar. Für getrennte Wartende die neue Leitung mit stabilen Kennungen verwenden.

## Lokaler GPU-Dienst

Im geklonten Repository unter Windows mit aktuellem Rust Stable und den MSVC-Buildwerkzeugen einmal lokal bauen und prüfen.

~~~powershell
git pull --ff-only
.\tools.cmd pruefung
~~~

Die Probe startet eigene kurzlebige Testprozesse mit getrenntem Speicherbuch. Sie misst die Planung, das Lesen, die Zusagen und den Abbruch eines Clients. Sie lädt keine Modelle. Für die Nutzung anschließend die lokale Instanz starten.

~~~powershell
.\target\release\gpuschlopf.exe --dienst
~~~

Der Benutzerprozess bleibt bis Strg+C aktiv. Keine Installation oder automatische Anmeldung. Ein Projekt kann ihn auch selbst starten, die Rückgabewerte stehen in [DIENST.md](DIENST.md). [Schnittstelle und Modellbudget](DIENST.md). Projekte können die Bibliothek über einen lokalen Cargo-Pfad einbinden. Der Dienst arbeitet nur für verbundene Projekte. Bestehende GPU-Anwendungen laufen unverändert weiter.

## Diagnose ohne Dienst

Lokale Hardwareauskunft mit einer dauerhaft geöffneten NVML-Sitzung.
Der Prozess wartet auf Eingaben. Er installiert keinen Windows-Dienst,
öffnet keinen Netzwerkport und lädt keine Modelle.

## Windows x64

Im geklonten Repository mit aktuellem Rust Stable und den MSVC-Buildwerkzeugen:

~~~powershell
git pull --ff-only
.\tools.cmd
.\target\release\gpuschlopf.exe
~~~

Die Projektkonfiguration setzt target-cpu=native für den Bau auf dem
Zielrechner. Release verwendet Optimierungsstufe 3, Fat LTO, eine Codegen-Einheit
und panic abort. Nach einem CPU-Wechsel mit einem frischen Zielverzeichnis
neu bauen. Keine EXE zwischen Rechnern übertragen. GitHub führt die Prüfung
in einem temporären Verzeichnis aus und veröffentlicht keine Binärpakete.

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
  gilt nur für GPUSchlopf und den ersten Adapterknoten. Es ist kein allgemeiner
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

## Lokaler Vergleich mit r3

~~~powershell
.\tools.cmd vergleich
~~~

Das Werkzeug entnimmt r3 (260de9a) aus dem lokalen Git-Verlauf, ohne
den Arbeitsstand umzuschalten. Es kompiliert beide Revisionen mit der lokalen
CPU-Konfiguration. Der Vergleich braucht eine vollständige Git-Historie bis r3,
zwei erfolgreiche Hardwareabfragen und einen funktionierenden Treiber.
Die CI verwendet stattdessen eine getrennte Testbibliothek mit zwei Geräten.

Der erste beobachtete Start wird separat protokolliert. Er garantiert keinen
kalten Betriebssystem-Cache. Dann folgen 20 Paare in wechselnder Reihenfolge.
Die äußere Stoppuhr erfasst jeweils Programmstart bis zur vollständigen Antwort
über eine Pipe sowie separat bis zum Prozessende. r3 baut NVML vor der Antwort
ab, die aktuelle Fassung erst beim Beenden. Anschließend folgen 20 frische Anfragen in einer laufenden
Sitzung mit jeweils 260 ms Abstand und direkt danach 20 Cache-Treffer. Die Pause
liegt außerhalb der Messung. Die Gegenprobe ist ein r3-Neustart je Anfrage.
Der Vergleich verlangt identische GPU-Namen und PCI-Adressen sowie Speicherwerte
für alle Geräte. Bei einer mehr als 10 % langsameren frischen Folgeabfrage
gegenüber r3 scheitert die Prüfung.

Die normale Anzeige nennt die Zeit ab Programmeinstieg bzw. eingelesener
Anfrage bis zur Ausgabe und einschließlich der gebündelten Hauptausgabe.
Die abschließende Zeitzeile ist dabei ausgenommen. Es wird keine alte
r2.referenz mehr gelesen. Nur der getrennte Vergleich beziffert die
Ersparnis innerhalb derselben Messanordnung. Konsolenzeiten und Pipe-Zeiten
nicht vermischen. Die CI-Zahlen mit simulierten Geräten sagen nichts über die
Treiberzeit auf dem Zielrechner aus.

[Projektkodex](KODEX.md)

Für den simulierten Windows-Test ersetzt die CI ausschließlich in separaten
Quellkopien beider Revisionen den Namen der Umgebungsvariable für das
NVML-Ersatzverzeichnis. Der reguläre Build bleibt unverändert. Auf dem
Zielrechner verwendet der Vergleich die echten Treiberpfade.

## Zeitvergleich r17 und r18

Im Repository unter Windows mit vollständiger Git-Historie ausführen.

~~~powershell
.\tools\latenz.cmd
~~~

Vier Messläufe je Revision in wechselnder Reihenfolge auf demselben Rechner. Der Befehl baut die Bibliothek aus r17 (95d3116) und dem aktuellen Stand mit identischem Prüfprogramm und nativen Release-Einstellungen. Dienst und Client laufen in getrennten Prozessen. Die Messpaare laufen nacheinander. Der einmalige Verbindungsaufbau wird getrennt ausgegeben. Die Probe simuliert zwei Karten. Gemessen werden 2.000 vollständige Zusagen mit bestätigter Freigabe und 800 Reaktivierungen eines geladenen Modells nach jeweils 11 ms Pause pro Revision. Das p99 wird aus allen Einzelmessungen je Revision berechnet. Pausen und die anschließende Rückmeldung warm() zählen nicht zur Reaktivierungszeit. Zyklus umfasst beide Aufrufe einschließlich der Rückmeldung. Es werden keine Modelle geladen. Die Zahlen hängen auch vom Aufwecken der Windows-Threads ab.

## DepotSchlopf und Ollama ab r12

Der [Vertrag für Protokoll 4](DIENST.md) beschreibt die vier Aufrufe für einen getrennten Modellprozess. Bereits vorhandene Clients mit Protokoll 3 bleiben lauffähig. DepotSchlopf bindet den neuen Weg direkt ein. Das frühere Beispiel papier ist ab r16 entfernt.

Unter Windows vergleicht der folgende Befehl r17 und r18 mit denselben simulierten Messwerten, je zweimal in umgekehrter Reihenfolge. Zuerst prüft eine simulierte Stunde mit konkurrierenden Modellprozessen die tatsächlich gewährten Arbeitssekunden. Pro Durchlauf misst er 2.000 Paare aus rechnen und fertig sowie 200 Platzanfragen. Keine Inferenz, keine Installation und keine Änderung am laufenden Dienst.

~~~powershell
.\tools\leitung.cmd
~~~
