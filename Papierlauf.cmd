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
cargo build --locked --release --bin gpuschlopf --example papier798 --target-dir target\papier || goto fehler
"%BIN%\examples\papier798.exe" check || goto fehler
echo [3/5] Erzeuge genau einen synthetischen Beleg.
cd /d "%RUN%\Depot" || goto fehler
cargo fetch --locked --target x86_64-pc-windows-msvc || goto fehler
mkdir "%RUN%\Probe\src" || goto fehler
copy /y "%ROOT%\tools\journal.toml" "%RUN%\Probe\Cargo.toml" >nul || goto fehler
copy /y "%ROOT%\tools\beleg.rs" "%RUN%\Probe\src\main.rs" >nul || goto fehler
copy /y Cargo.lock "%RUN%\Probe\Cargo.lock" >nul || goto fehler
cargo build --offline --release --manifest-path "%RUN%\Probe\Cargo.toml" --target-dir "%RUN%\journalbau" --config "build.rustflags=['-C','target-cpu=native']" || goto fehler
if exist "daten\journal.txt" goto fehler
if not exist "daten" mkdir "daten" || goto fehler
"%RUN%\journalbau\release\papierbeleg798.exe" || goto fehler
echo [4/5] Pruefe Dienst, starte bei Bedarf und warte auf den Testbericht.
"%BIN%\examples\papier798.exe" "%BIN%\gpuschlopf.exe" || goto fehler
echo BESTANDEN. Depot-Testfenster jetzt schliessen. GPUSchlopf kann offen bleiben.
pause
exit /b 0
:falsch
echo PR-Kopf weicht ab. Kein Start.
:fehler
echo NICHT BESTAETIGT. Meldung oben pruefen. Ggf. Depot-Testfenster schliessen.
pause
exit /b 1
