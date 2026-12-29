# GpuSchlopf r21

[Tray 1.0 für Windows x64](Tray/README.md) startet GpuSchlopf ohne Konsolenfenster. Nach dem ersten Dienststatus ist der Autostart für das eigene Windows-Konto standardmäßig aktiv. Über **Einstellungen → Mit Windows starten** lässt er sich dauerhaft ausschalten. Der bisherige Konsolenstart bleibt separat verfügbar.

[TENTAKEL 1.1](TENTAKEL.md) ergänzt Transport 5 um eine reine Statusleitung. Die bisherigen Wege 3 und 4 bleiben erhalten. Die r21-Konsolenversion bestand den Windows-Selbsttest und meldete auf dem Zielrechner eine betriebsbereite GPU. Die Tray-Anzeige, die Anmeldung mit Autostart und die echte Modellberechnung bleiben auf Windows zu prüfen.

r21 ist der eingefrorene Quellstand für TENTAKEL 1.1.0. Der Vertrag in TENTAKEL.md, die Beispielantworten und die Tests bilden die Referenz. Änderungen am Dienst erfordern einen neuen, getrennt geprüften Stand. Keine automatische Aktualisierung. Bei einem Wechsel den alten Ordner getrennt behalten und die gemeinsamen Betriebsdaten im Stillstand sichern. Vor der produktiven Nutzung müssen echte GPU-Arbeit einschließlich Fehlerbehandlung und Konkurrenz auf dem Zielrechner geprüft sein.

Seit r19 schreibt GpuSchlopf pro vollständig gemeldetem Schritt einen dauerhaften Eintrag ins TENTAKEL-Auftragsbuch. Die Zeit- und Platzbuchung bleibt getrennt. Siehe TENTAKEL.md für das Wiederanlaufverhalten.

Der [optionale Prüfstand für TENTAKEL](tests/blood/README.md) untersucht verspätete Antworten, Neustarts und konkurrierende Rechenfenster. Der Dienst und sein regulärer Build benötigen kein Blood.

Der historische Papierlauf für PR 799 ist keine aktuelle Einbauanweisung. Kein Start von DepotSchlopf für die Schnittstellenprüfung erforderlich.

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

## Zeitvergleich r14 und r15

Im Repository unter Windows mit vollständiger Git-Historie ausführen.

~~~powershell
.\tools\latenz.cmd
~~~

Vier Messläufe je Revision in wechselnder Reihenfolge auf demselben Rechner. Der Befehl baut die Bibliothek aus r14 (558f468) und dem aktuellen Stand mit identischem Prüfprogramm und nativen Release-Einstellungen. Alle Prozesse laufen nacheinander. Die Probe simuliert zwei Karten. Gemessen werden 2.000 vollständige Zusagen mit bestätigter Freigabe und 800 Reaktivierungen eines geladenen Modells nach jeweils 11 ms Pause pro Revision. Das p99 wird aus allen Einzelmessungen je Revision berechnet. Pausen und die anschließende Rückmeldung warm() zählen nicht zur Reaktivierungszeit. Zyklus umfasst beide Aufrufe einschließlich der Rückmeldung. Es werden keine Modelle geladen. Die Zahlen hängen auch vom Aufwecken der Windows-Threads ab.

## DepotSchlopf und Ollama ab r12

Der [Vertrag für Protokoll 4](DIENST.md) beschreibt die vier Aufrufe für einen getrennten Modellprozess. Bereits vorhandene Clients mit Protokoll 3 bleiben lauffähig. DepotSchlopf bindet den neuen Weg direkt ein. Das frühere Beispiel papier ist ab r16 entfernt.

Unter Windows vergleicht der folgende Befehl r14 und r15 mit denselben simulierten Messwerten, je zweimal in umgekehrter Reihenfolge. Zuerst prüft eine simulierte Stunde mit konkurrierenden Modellprozessen die tatsächlich gewährten Arbeitssekunden. Pro Durchlauf misst er 2.000 Paare aus rechnen und fertig sowie 200 Platzanfragen. Keine Inferenz, keine Installation und keine Änderung am laufenden Dienst.

~~~powershell
.\tools\leitung.cmd
~~~
