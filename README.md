# GPUSchlopf · r3

Die Windows-x64-EXE liest Grafikadapter direkt über DXGI und NVIDIA-Messwerte
über die Treiberbibliothek NVML. Sie startet keine Kindprozesse, installiert
keinen Dienst und sendet keine Daten. Unter Linux wird nur NVML abgefragt.

## Sofort starten

Unter **Actions → Windows x64** das Artefakt **GPUSchlopf-Windows-x64-r3**
entpacken und **gpuschlopf.exe** öffnen. Die Schlusszeile zeigt die aktuelle
Dauer ab Programmeinstieg bis nach der Abfrage. Die Wartezeit auf die
Eingabetaste zählt nicht mit. Für Skripte gilt "gpuschlopf.exe --ohne-pause".
Mit "--zeiten" erscheinen zusätzlich die einzelnen Zeiten.

DXGI überspringt Softwareadapter. NVIDIA-Geräte werden unabhängig aufgelistet,
auch wenn sie in der Windows-Liste fehlen. Die beiden Listen nicht addieren.
NVML kommt aus dem Systemverzeichnis oder dem NVIDIA-Unterordner NVSMI
unter Program Files. Eine fehlende Bibliothek, keine NVIDIA-Karte oder eine
unlesbare Geräteidentität führen zu Exitcode 1. Bereits verfügbare Daten
bleiben sichtbar. Fehlende Sensorwerte erscheinen als Strich. Die
Speicherwerte stammen direkt vom Treiber und sind Momentaufnahmen in MiB.

## Einmalig auf dem eigenen Rechner vergleichen

1. Statt des Einzelpakets **GPUSchlopf-Vergleich-r2-r3** vollständig in
   einen eigenen beschreibbaren Ordner entpacken.
2. **vergleich.exe** starten. Nur dieses getrennte Messwerkzeug startet beide
   Programme. Das enthaltene historische r2 verwendet seine alten Hilfsprogramme.
3. Danach **gpuschlopf.exe** im selben Ordner starten. Für den Alltag genügen
   diese Datei und die erzeugte **r2.referenz**.

Der Vergleich verwirft je einen Aufwärmlauf und wechselt für 20 Messpaare
die Reihenfolge. Die externe Stoppuhr erfasst Start bis Prozessende,
Median und p95. Über 10 % Rückschritt im Median liefert Exitcode 1.
Die normale Anzeige vergleicht dagegen die Dauer ab main mit dem r2-Median
ab main. Sie schätzt den Unterschied zum früheren Lauf, einschließlich
Ausgabe und Schwankungen der Systemlast. Die Vergleichsläufe schreiben
in eine Pipe, die interaktive Ausgabe kann langsamer sein. Die Referenz
enthält Zeit, Betriebssystem, Architektur, NVIDIA-Treiber, PCI-Adressen
und Kartennamen. Sie bleibt lokal. Nach Rechnerwechsel neu messen.
Bei fehlender oder unpassender Referenz, unvollständigem Speicherabruf
oder DXGI-Fehler erscheint keine Ersparnis. Zum Zurücksetzen die Datei löschen.

Der Windows-Runner prüft den Sonderfall ohne NVIDIA-Bibliothek mit
"--ohne-treiber". Er schreibt dabei keine Referenz. Die Zahlen dieses Laufs
sind keine Messung der GPU-Telemetrie. Die Vergleichsbasis ist der Commit
8849b5ed083ee7f24eec01e3617ab117b78d4014 mit demselben Compilerprofil.

## Entwicklung

Rust Stable, cargo test --locked, cargo clippy --locked --all-targets -- -D warnings.
Das portable Profil tuned verwendet Stufe 3, Fat LTO, eine Codegen-Einheit und
panic abort. Unter Windows erstellt tools\profile.cmd zusätzlich release und
target\native\tuned für den eigenen Prozessor. Für optionales Profiltraining
unter Windows x64 MSVC erst "rustup component add llvm-tools-preview --toolchain stable",
dann "tools\profile.cmd pgo" mit funktionierender NVIDIA-Abfrage ausführen.
Die fünf Trainingsläufe instrumentieren die Anwendung. Ergebnis unter target\pgo\tuned.
Native und PGO nur lokal einsetzen und separat gegen tuned messen.

Der Rust-Code erlaubt unsichere Aufrufe ausschließlich in src/win.rs für
die typisierten Windows-Bindungen. NVML wird über nvml-wrapper geladen.
Rechenaufträge und Modelle sind noch nicht aktiv. Siehe [Projektkodex](KODEX.md).
