# GpuSchlopf Tray 1.0 für Windows x64

Die [Bedienanleitung](START.txt) gehört zum privaten Paket. Der Quellstand enthält keine ausführbare Datei. Die Tray-Version startet einen eigenen Hintergrundprozess mit der Dienstlogik von r21 und der Schnittstelle TENTAKEL 1.1.0. Vor dem Wechsel alle Aufträge und Modellprozesse abschließen und den alten Konsolendienst beenden. Nur `GPUSchlopf-Tray.exe` aus einem dauerhaften Ordner starten.

## Anmeldung und Bedienung

Beim ersten Dienststatus richtet die Oberfläche den Autostart unter `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` als Wert `GPUSchlopf-Tray` ein. Die Auswahl unter **Einstellungen → Mit Windows starten** wird respektiert. **Dienst aktiv** steuert die Pause davon unabhängig. Die Einstellungen liegen unter `HKCU\Software\GPUSchlopf\Tray`. Vor dem Verschieben oder Löschen der EXE den Autostart ausschalten.

Ein Linksklick zeigt die letzte Messung. **Jetzt prüfen** fordert eine frische Statusauskunft an. Die fünf Farben gelten dienstweit. Das Menü verweigert das Beenden, solange Arbeit, Plätze oder Antworten offen sind. Die Oberfläche erzeugt keine periodischen GPU-Abfragen.

## Prüfen und bauen

Unter Linux mit Python 3, GCC, MinGW-w64 und Rust Stable im Stammverzeichnis des Repositorys ausführen. Die fünf ICO-Dateien sind bereits vorhanden. Für ein Neuzeichnen mit Inkscape und ImageMagick 7 im Ordner Tray optional `bash icons.sh` verwenden.

```sh
rustup target add x86_64-pc-windows-gnu
git worktree add ../gpuschlopf-r21 9cf7da2
(cd ../gpuschlopf-r21 && cargo fetch --locked)
cd Tray
python3 check_pref.py
python3 build.py ../../gpuschlopf-r21 test
python3 build.py ../../gpuschlopf-r21
```

Der letzte Befehl erzeugt `Tray/GPUSchlopf-Tray.exe`. Falls die Distribution den Präprozessor mit Suffix installiert, vor dem Build `export WINDCPP=x86_64-w64-mingw32-cpp-posix` setzen.

Das Skript prüft die r21-Quellen gegen `r21.sha256`. Es ergänzt Meldepunkte und die Abschaltsperre ausschließlich in einer Arbeitskopie unter `Tray/build`. Diese Quellen liegen seit dem Wechsel des Dienstes zu Blood nicht mehr im Stammverzeichnis. Der Bau verwendet deshalb einen Checkout von 9cf7da2. Die Konsolenversion entsteht mit `tools.cmd` aus `blood/`. Die Autostartprüfung verwendet eine simulierte Registrierung. Für die Abnahme auf Windows die erste Anmeldung, das Abschalten und eine weitere Anmeldung mit ausgeschaltetem Autostart prüfen.
