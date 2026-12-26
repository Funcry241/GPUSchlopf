@echo off
setlocal EnableExtensions DisableDelayedExpansion
cd /d "%~dp0" || goto fehler
title GPUSchlopf r18 - Papierlauf 798
echo Nur Papiergeld mit einem synthetischen Testbeleg. Keine parallelen Modellauftraege starten.
if not defined LOCALAPPDATA goto fehler
set "PIN=a49edfb4ad0b77799f66a3cae987680b39c94a36"
set "ROOT=%CD%"
set "RUN=%LOCALAPPDATA%\GPUSchlopf-Test\Papier798-%RANDOM%-%RANDOM%"
set "BIN=%ROOT%\target\papier\release"
where git >nul || goto fehler
where cargo >nul || goto fehler
where rustc >nul || goto fehler
if exist "%RUN%" goto fehler
mkdir "%RUN%" || goto fehler
echo Pruefordner "%RUN%"
echo [1/5] Hole DepotSchlopf PR 798 und pruefe den Commit.
git init -q "%RUN%\Depot" || goto fehler
git -C "%RUN%\Depot" fetch --no-tags --depth=1 https://github.com/Funcry241/DepotSchlopf.git refs/pull/798/head || goto fehler
set "IST="
for /f %%G in ('git -C "%RUN%\Depot" rev-parse --verify FETCH_HEAD') do set "IST=%%G"
if not "%IST%"=="%PIN%" goto falsch
git -C "%RUN%\Depot" checkout -q --detach "%PIN%" || goto fehler
if not exist "%RUN%\Depot\DepotSchlopf.cmd" goto fehler
echo [2/5] Baue GPUSchlopf und Teststeuerung lokal.
cargo build --locked --release --lib --bin gpuschlopf --target-dir target\papier || goto fehler
rustc --edition=2021 -C opt-level=3 -C target-cpu=native -C panic=abort tools\papier.rs --extern "gpuschlopf=%BIN%\libgpuschlopf.rlib" -L "dependency=%BIN%\deps" -o "%RUN%\test.exe" || goto fehler
"%RUN%\test.exe" check || goto fehler
echo [3/5] Erzeuge genau einen synthetischen Beleg.
cd /d "%RUN%\Depot" || goto fehler
set "LIB=%RUN%\journalbau\release"
cargo build --release --locked -p depot_kern -p depot_journal --lib --target-dir "%RUN%\journalbau" --config "build.rustflags=['-C','target-cpu=native']" || goto fehler
rustc --edition=2021 -C opt-level=3 -C target-cpu=native "%ROOT%\tools\beleg.rs" --extern "depot_kern=%LIB%\libdepot_kern.rlib" --extern "depot_journal=%LIB%\libdepot_journal.rlib" -L "dependency=%LIB%\deps" -o "%RUN%\beleg.exe" || goto fehler
if exist "daten\journal.txt" goto fehler
if not exist "daten" mkdir "daten" || goto fehler
"%RUN%\beleg.exe" || goto fehler
echo [4/5] Pruefe Dienst, starte bei Bedarf und warte auf den Testbericht.
"%RUN%\test.exe" "%BIN%\gpuschlopf.exe" || goto fehler
echo BESTANDEN. Depot-Testfenster jetzt schliessen. GPUSchlopf kann offen bleiben.
pause
exit /b 0
:falsch
echo PR-Kopf weicht ab. Kein Start.
:fehler
echo NICHT BESTAETIGT. Meldung oben pruefen. Ggf. Depot-Testfenster schliessen.
pause
exit /b 1
