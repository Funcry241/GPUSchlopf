# GPUSchlopf
Gemeinsame lokale GPU-Verwaltung, intelligente Rechenauftragsverteilung und ressourcenschonender Betrieb lokaler KI-Modelle.

## r1 · Hardware erkennen

Die erste Version zeigt einmalig die Windows-Grafikadapter und die Messwerte aller
von NVIDIA gemeldeten GPUs an. Sie lädt keine Modelle, führt keine Benchmarks aus
und sendet keine Daten. Es wird kein Dienst installiert.

### Windows x64

1. Unter **Actions → Windows x64** einen erfolgreichen Lauf öffnen.
2. Unter **Artifacts** das Archiv **GPUSchlopf-Windows-x64-r1** herunterladen und entpacken.
3. **gpuschlopf.exe** starten. Mit der Eingabetaste das Fenster schließen.

Für Skripte gilt `gpuschlopf.exe --ohne-pause`. Exitcode 0 steht für eine vollständig
eingelesene NVIDIA-Abfrage. Fehlende Sensorwerte erscheinen als Strich. Die separate
Windows-Liste kann abweichen. Sie dient als Gegenprobe und wird nicht zur Anzahl der
NVIDIA-Karten addiert. Die PCI-Adresse unterscheidet baugleiche Karten.

Die Windows-Liste nutzt PowerShell und CIM. Die Messwerte benötigen nvidia-smi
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
