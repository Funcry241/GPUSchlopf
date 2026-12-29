# Krake neben der Uhr

Die Oberfläche startet `gpuschlopf.exe --host` aus demselben Ordner als Hintergrundprozess und zeigt dessen Stand. Einrichten und Aktualisieren übernimmt `Dienst starten.cmd`, siehe [README](../README.md#einrichten-und-starten). Die [Bedienung](START.txt) ist getrennt beschrieben.

## Anmeldung und Bedienung

Beim ersten Dienststatus richtet die Oberfläche den Autostart unter `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` als Wert `GPUSchlopf-Tray` ein. Die Auswahl unter **Einstellungen → Mit Windows starten** wird respektiert. **Dienst aktiv** steuert die Pause davon unabhängig. Die Einstellungen liegen unter `HKCU\Software\GPUSchlopf\Tray`. Vor dem Verschieben oder Löschen der EXE den Autostart ausschalten.

Ein Linksklick zeigt die letzte Messung. **Jetzt prüfen** fordert eine frische Statusauskunft an. Die fünf Farben gelten dienstweit. Das Menü verweigert das Beenden, solange Arbeit, Plätze oder Antworten offen sind. Die Oberfläche erzeugt keine periodischen GPU-Abfragen.

## Aktualisierung

Beim Start ruft die Oberfläche einmal `einrichten.ps1` auf und beendet sich. Das Skript fragt GitHub nach der neuesten Fassung und startet danach die Oberfläche mit `--gestartet`. Ohne Netz startet die vorhandene Fassung nach höchstens zehn Sekunden. Meldet sich eine neue Fassung nicht, kommt die vorherige aus dem Ordner `vorher` zurück. Läuft das neue Programm gar nicht, bleibt der bisherige Dienst unberührt. Die Datei `gesperrt` merkt sich, welche Fassung hier nicht startet.

Ein laufender Dienst wird nur abgelöst, wenn `gpuschlopf.exe --belegt` 0 liefert, 10 heißt belegt. Der Aufruf liest die Bücher und das Lagebild und funktioniert auch bei einem Dienst ab r12.

## Prüfen und bauen

`bauen.cmd DIENST_EXE ZIELORDNER FASSUNG` erzeugt das Paket. Nötig sind LLVM und das Windows SDK. Die Windows-CI prüft damit Meldungen, Beenden, Ablösung, Aktualisierung, Rückfall und den Start aus dem Autostart mit simulierten Karten. `python3 check_pref.py` prüft die Autostartregeln unter Linux mit GCC. Für ein Neuzeichnen der Symbole mit Inkscape und ImageMagick 7 `bash icons.sh` verwenden.

Eine echte Windows-Anmeldung und echte Karten sind noch nicht geprüft. Die Programme sind nicht signiert.
