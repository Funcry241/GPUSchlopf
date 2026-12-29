# Zeitbudget in Blood

`budget.blood` beantwortet zwei Fragen des Dienstes in [Blood](https://github.com/anomalyco/blood) 0.0.26: Passt eine Dauer noch ins Budget, und wie viel Zeit ist übrig? Das Zeitbuch, die Grenzwerte und der Wiederanlauf bleiben in Rust.

Rust ist der Standard. Zum Zuschalten unter Windows (Blood, LLVM und Visual Studio Build Tools nötig):

1. Im Ordner `blood` bauen: `blood build gpuschlopf_budget --emit cdylib -o gpuschlopf_budget.dll`
2. Die DLL neben `gpuschlopf.exe` legen, etwa nach `target\release`.
3. Den Dienst mit der Umgebungsvariable `GPUSCHLOPF_BLOOD=1` starten. Er meldet `Zeitbudget: Blood`.

Fehlt die DLL, passt ihre Version nicht oder tritt in Blood ein Laufzeitfehler auf, rechnet Rust. Zum Abschalten die Variable entfernen.

Vergleich beider Rechenwege: `GPUSCHLOPF_BLOOD_LIB` auf die Bibliothek setzen und `cargo test --release --lib -- --ignored blood --nocapture` ausführen.

Blood ist laut Hersteller sehr früh, nicht für den Produktivbetrieb gedacht und vor 1.0 ohne Abwärtskompatibilität.
