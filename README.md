# GPUSchlopf
Gemeinsame lokale GPU-Verwaltung, intelligente Rechenauftragsverteilung und ressourcenschonender Betrieb lokaler KI-Modelle.

## r2 · Hardware erkennen

GPUSchlopf zeigt einmalig die Windows-Grafikadapter und die Messwerte aller
von NVIDIA gemeldeten GPUs an. Sie lädt keine Modelle, führt keine Benchmarks aus
und sendet keine Daten. Es wird kein Dienst installiert.

### Windows x64

1. Unter **Actions → Windows x64** einen erfolgreichen Lauf öffnen.
2. Unter **Artifacts** das Archiv **GPUSchlopf-Windows-x64-r2** herunterladen und entpacken.
3. **gpuschlopf.exe** starten. Mit der Eingabetaste das Fenster schließen.

Für Skripte gilt `gpuschlopf.exe --ohne-pause`. Exitcode 0 steht für eine vollständig
eingelesene NVIDIA-Abfrage. Fehlende Sensorwerte erscheinen als Strich. Die separate
Windows-Liste kann abweichen. Sie dient als Gegenprobe und wird nicht zur Anzahl der
NVIDIA-Karten addiert. Die PCI-Adresse unterscheidet baugleiche Karten.

Windows fragt beide Quellen parallel ab. Die Windows-Liste nutzt PowerShell und CIM. Die Messwerte benötigen nvidia-smi
aus dem Treiberpaket in System32 oder im NVIDIA-Ordner NVSMI unter Program Files.
Unter Linux wird nur nvidia-smi im Suchpfad abgefragt. Speicherwerte sind Momentaufnahmen
in MiB. Der Treiber kann einen Teil des Speichers reservieren.

### Entwicklung

Mit aktuellem Rust Stable im Projektverzeichnis ausführen.

```sh
cargo test --locked
cargo run --locked -- --ohne-pause
```

## Ausblick

Die geplante Auftragsverwaltung soll lokale Modelle bei Bedarf zeitversetzt aktivieren.
Im Sparbetrieb erhält jedes Modell höchstens drei Minuten pro zehn Minuten.
Freie Zeit verfällt. Ohne Auftrag bleiben die Modelle in Ruhe. Ob sie im Speicher
bleiben oder entladen werden, hängt künftig von Speicherbedarf und Messungen ab.
Siehe [Projektkodex](KODEX.md).

## Leistung prüfen

Die portable Windows-EXE nutzt das Profil **tuned**. Mit
`gpuschlopf.exe --zeiten --ohne-pause` erscheinen die Zeiten beider Abfragen
und die Gesamtdauer ab Programmeinstieg. Die Abfragen überlappen sich.
Ihre Zeiten dürfen daher nicht addiert werden. Beide Fremdprozesse bleiben
Kostenfaktoren. Bei fehlgeschlagenem Threadstart erfolgt die Gegenprobe seriell.

Mit Rust Stable und den Windows-Buildwerkzeugen in PowerShell im Projektordner:

```powershell
# Portable Referenz, portable Optimierung und lokaler CPU-Build
.\tools\vergleich.ps1 -NurBuild
# Zusätzlich echte Startzeiten und Speicher auf einem NVIDIA-Rechner messen
.\tools\vergleich.ps1
# Optional einmalig LLVM-Werkzeuge installieren, dann PGO trainieren und messen
rustup component add llvm-tools-preview --toolchain stable
.\tools\vergleich.ps1 -Pgo
```

| Profil | Optionen | EXE im Verzeichnis |
| --- | --- | --- |
| release | opt-level 3, Cargo-Standard | target/release |
| tuned | zusätzlich Fat LTO, eine Codegen-Einheit, panic abort | target/tuned |
| native | tuned und target-cpu=native | target/native/tuned |
| pgo | native und Profil aus fünf lokalen Hardwareabfragen | target/pgo/tuned |

Native und PGO bleiben auf dem jeweiligen Rechner. GitHub liefert nur tuned aus.
Das Skript wechselt die Startreihenfolge, verwirft den ersten Lauf je Profil
und schreibt neun Messungen je Profil nach `target/vergleich.csv`. Gemessen
wird vom Prozessstart bis zur Ausgabe der Gesamtzeit. PeakBytes ist der maximale
Arbeitssatz des Hauptprozesses bis dahin, ohne Kindprozesse und Grafikspeicher.
Für Vergleiche Treiberstand, CPU und Hintergrundlast festhalten. PGO-Trainingsdaten
liegen lokal unter target. Ein fehlgeschlagener NVIDIA-Abruf beendet den Vergleich.

### Automatische Prüfung

`cargo run --locked --profile tuned --example vergleich` prüft die Textausgabe
gegen den Parser aus r1 (4cc8246). Nach dem Aufwärmen folgen abwechselnd
15 Blöcke je 30.000 Zeilen pro Version. Ausgabe in ns pro Zeile als Median
und 90. Perzentil der Blockmittel. Die vorläufige Toleranz beträgt 10 % über
dem r1-Median. Sie soll Ausreißer auf geteilten Rechnern abfangen. Der Test
erkennt keine kleineren Rückschritte gegenüber schnelleren Zwischenständen.
Die Windows-Prüfung führt ihn für release, tuned und native aus. Sie setzt
keine NVIDIA-Karte voraus. Echte Gesamtzeit und Speicher sind lokal zu prüfen.

Die Messzeile wird ohne Hilfsvektor und ohne eigene Zeichenkette je Sensor
formatiert. Der Test umfasst diese Arbeit, keine Treiberabfrage. Für diese
kurzen, variablen Textfelder gibt es bislang keinen belegten Vorteil expliziter
SIMD-Instruktionen. Der Compiler darf automatisch vektorisieren.
