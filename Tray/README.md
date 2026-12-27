# GPUSchlopf Tray 1.1.0 für Windows x64

Die [Bedienanleitung](START.txt) gehört zum privaten Paket. Der Quellstand enthält keine ausführbare Datei. Die Tray-Version startet einen eigenen Hintergrundprozess mit der Dienstlogik von r21 und der Schnittstelle TENTAKEL 1.1.0. Vor dem Wechsel alle Aufträge und Modellprozesse abschließen und den alten Konsolendienst beenden. Nur `GPUSchlopf-Tray.exe` aus einem dauerhaften Ordner starten.

## Anmeldung und Bedienung

Beim ersten Dienststatus richtet die Oberfläche den Autostart unter `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` als Wert `GPUSchlopf-Tray` ein. Die Auswahl unter **Einstellungen → Mit Windows starten** wird respektiert. **Dienst aktiv** steuert die Pause davon unabhängig. Die Einstellungen liegen unter `HKCU\Software\GPUSchlopf\Tray`. Vor dem Verschieben oder Löschen der EXE den Autostart ausschalten.

Ein Linksklick zeigt die letzte Messung. **Jetzt prüfen** fordert eine frische Statusauskunft an. Die fünf Farben gelten dienstweit. Das Menü verweigert das Beenden, solange Arbeit, Plätze oder Antworten offen sind. Die Oberfläche erzeugt keine periodischen GPU-Abfragen.

## Automatische Programmupdates

Die Krake prüft drei Minuten nach dem Start, danach im Abstand von zehn Minuten auf eine neuere Version. Die Zeile oben im Menü zeigt den Stand. **Jetzt prüfen** bleibt eine zusätzliche Abfrage der GPU-Messwerte. Bei abgeschaltetem Dienst bleibt die Krake für Programmupdates aktiv. Die gewählte Pause bleibt über den Wechsel erhalten.

Für künftige Updates braucht das Benutzerkonto Schreibrechte im Tray-Ordner, Windows PowerShell 5.1, Git, Rust mit Cargo für MSVC x64 und die Visual Studio C++ Build Tools mit Windows SDK. Der Quellstand kommt per HTTPS aus `Funcry241/GpuSchlopf`. Die Krake übermittelt keine GPU-Werte, Aufträge oder Depotdaten. Es gibt keinen Upload von Binärdateien.

1. Nur ein höherer Wert von `Tray/VERSION` im Format `X.Y.Z` auf `main` kommt infrage. Die Windows-Läufe `windows.yml` und `tray.yml` müssen für genau diesen Commit auf `main` nach einem Push erfolgreich sein. Bei jedem gewünschten Tray-Update die Version erhöhen.
2. In einem leeren temporären Ordner lädt Git den festgestellten Commit. Der eingebettete Bauablauf prüft die Liste `r21.sha256` gegen den lokal festgelegten Abdruck und die Dateien einzeln. Der Build nutzt `--locked`. Ein Wechsel des eingefrorenen r21-Kerns braucht ein getrennt geprüftes Paket.
3. Vor dem Wechsel prüft die Krake Windows-Format, Dateiabdruck, Versionsantwort und den weiterhin aktuellen Stand von `main`. Der eigene Dienst muss zuerst mit seiner Abschaltsperre den Leerlauf bestätigen. Bei Belegung wird der Versuch verschoben. Eine Pause ohne Dienst gilt als Leerlauf.
4. Erst nach Einmalzusage und Ende der alten Oberfläche ersetzt der Helfer die Datei am selben Ort. Der vorherige Stand bleibt als `.vorher` erhalten. Meldet der neue Prozess innerhalb von 30 Sekunden einen Startfehler, wird der vorherige Stand wiederhergestellt und der betroffene Commit als `.abgelehnt` vermerkt. Laufende Prozesse werden dafür nie erzwungen beendet.

Bei fehlender Verbindung, fehlenden Werkzeugen oder ausstehenden Prüfungen läuft die vorhandene Version weiter. Nach der nächsten Prüfung wird der Menütext aktualisiert.

## Prüfen und bauen

In einer Windows-Arbeitskopie mit LF-Zeilenenden baut `./Tray/build-windows.ps1 -Tests` die native Windows-Fassung. `./Tray/update_tests.ps1` prüft die Versionsauswahl, die Bindung an die Windows-Läufe, den Abbruch ohne Zusage und den Rückfall in einem temporären Verzeichnis ohne Netzwerkzugriff.

Unter Linux mit Python 3, GCC, MinGW-w64 und Rust Stable im Stammverzeichnis des Repositorys ausführen. Die fünf ICO-Dateien sind bereits vorhanden. Für ein Neuzeichnen mit Inkscape und ImageMagick 7 im Ordner Tray optional `bash icons.sh` verwenden.

```sh
rustup target add x86_64-pc-windows-gnu
cargo fetch --locked
cd Tray
python3 check_pref.py
python3 check_update.py
python3 build.py .. test
python3 build.py ..
```

Der letzte Befehl erzeugt `Tray/GPUSchlopf-Tray.exe`. Falls die Distribution den Präprozessor mit Suffix installiert, vor dem Build `export WINDCPP=x86_64-w64-mingw32-cpp-posix` setzen.

Das Skript prüft die r21-Quellen gegen `r21.sha256`. Es ergänzt Meldepunkte und die Abschaltsperre ausschließlich in einer Arbeitskopie unter `Tray/build`. Der reguläre Cargo-Build im Stammverzeichnis bleibt der Konsolen-Build. Die Autostartprüfung verwendet eine simulierte Registrierung. Für die Abnahme auf Windows die erste Anmeldung, das Abschalten und eine weitere Anmeldung mit ausgeschaltetem Autostart prüfen.
