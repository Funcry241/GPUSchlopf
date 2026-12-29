# Der Dienst in Blood

Vergabe, Zeitbudget, Reihenfolge, TENTAKEL, Prozessüberwachung, Steuerleitung, Treiberabfrage und Anzeige sind in [Blood](https://github.com/anomalyco/blood) 0.0.26 geschrieben. Protokolle 3, 4 und 5 und das Lagebild bleiben unverändert. Seit r22 kennzeichnet das Zeitbuch erweiterte Buchungen mit `T`. Zum Umstieg die [Hinweise für r24](../README.md) beachten.

| Datei | Inhalt |
|---|---|
| `main` | Programmstart, `--dienst`, `--status-v1`, `--bilanz`, `--abloesen`, Anzeige |
| `dienst` | Verbindungen, Sensorauftrag, Betrieb |
| `wirt`, `tray` | Hintergrundprozess für das Symbol neben der Uhr (`--host`) und Ablösen eines alten Dienstes |
| `leitung` | Pipe und Lagebild |
| `vergabe`, `platz`, `auftrag` | Protokoll 3, 4 und TENTAKEL mit ihren Büchern |
| `budget`, `plan` | Rechenzeit und Reihenfolge |
| `umwelt` | Prozesse, Windows-Jobs, Anmeldesitzung |
| `karten`, `hardware` | NVML und Rechnerdaten |
| `tests`, `probe` | Regeltests und Prüfprogramm für `cargo test` |

## Schnittstelle für den Tray

`--host` in `wirt.blood` verbindet die Oberfläche aus [Tray](../Tray/README.md) mit diesen Funktionen aus `tray.blood`. Einen Prüfstart nutzt sie nicht, neue Fassungen prüft die Einrichtung.

- `--revision` liefert den Prozesscode 24. `--status` prüft über die reine Statusleitung, ob der Dienst bereit oder eingeschränkt ist. `--abgleichen` fordert einmalig den regulären Abgleich beim laufenden Dienst an. Rückgabecode 0 bestätigt die jeweilige Prüfung. Kein Aufruf ersetzt die gezielte Freigabe eines Auftrags.
- `Buch.tray_zeile(cards, alter_ms)` liefert die S-Zeile ohne Umbruch, einschließlich der verbrauchten Zeit je aktivem Modell. Bei einer R-Anfrage die Messung über die Statusleitung erneuern. Der Host übernimmt Ausgabe und Fehleranzeige außerhalb der Kernsperre.
- Den Host vor Annahme der ersten Leitung mit `TraySchutz { aktiv: true, pruefstart: ... }` im Kern einrichten. Beim Prüfstart ist nur der exakte Statusgruß erlaubt. Erst nach G und erfolgreicher frischer Prüfung mit `pruefstatus` darf `k.tray.freigeben` die Arbeit zulassen.
- Q und der Verlust der Oberfläche müssen unter der Kernsperre `k.tray_stopp()` verwenden. Offene Antworten, Wartende, Aufträge und Plätze verhindern den Stopp. Nach einem erfolgreichen Stopp darf auch eine bestehende Leitung keine neue Zusage mehr erhalten.

## Bauen unter Windows x64

Nur für Änderungen am Programm. Zum Benutzen genügt `Dienst starten.cmd`, siehe [README](../README.md#einrichten-und-starten).

1. Visual Studio Build Tools mit C++ und Windows SDK sowie LLVM ab Version 16 installieren. `clang` und `lld-link` müssen im Suchpfad stehen.
2. In PowerShell Blood in genau dieser Version einrichten:

~~~powershell
curl.exe -fsSL -o install.ps1 https://raw.githubusercontent.com/anomalyco/blood/v0.0.26/tools/install/install.ps1
.\install.ps1 -Version 0.0.26 -ExpectedSha256 99ce754484151e748bb0a02d67c5e2889c25ba56f1b1a805a28bc4d96d3f3cbb
~~~

3. `%LOCALAPPDATA%\Programs\Blood\bin` in den Suchpfad aufnehmen und `tools.cmd` ausführen. Das Programm liegt danach unter `target\release`.

Rust ist für den Dienst nicht nötig, nur für die Tests und für Projekte, die die Bibliothek in `src/` einbinden.

## Prüfen

    cd blood
    blood check
    blood test
    blood build gpuschlopf.probe.main -o ../target/blood/probe.exe
    cd ..
    cargo test

Unter Linux heißt die Datei `target/blood/probe`. Die Tests starten das Prüfprogramm mit simulierten Karten und echten Prozessen. Es gehört nicht zur Auslieferung.

## Einordnung

Der Hersteller bezeichnet Blood als sehr früh und nicht für den Produktivbetrieb gedacht, Windows als experimentell. Vor Version 1.0 gibt es keine Abwärtskompatibilität. Deshalb ist die Version in `package.blood` festgelegt und wird nur zusammen mit grünen Tests gewechselt.

Einen Laufzeitfehler beantwortet der Dienst mit dem Ende des Prozesses. Beim nächsten Start gelten die Bücher, offene Zusagen bleiben gesperrt.
