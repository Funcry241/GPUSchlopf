@echo off
setlocal
cd /d "%~dp0"
cargo build --release --locked || exit /b 1
cargo build --release --locked --example papier || exit /b 1
cargo build --release --locked --example pruefung || exit /b 1
if /I "%~1"=="pruefung" (
  cargo test --release --locked --test dienst warme_zusage -- --nocapture || exit /b 1
  target\release\examples\pruefung.exe target\release\gpuschlopf.exe || exit /b 1
  exit /b 0
)
if /I not "%~1"=="vergleich" exit /b 0
cargo build --locked --release --example vergleich || exit /b 1
set "BASE=260de9ae9d5d4a1c50a3a19cdc96a7e7c0893d25"
set "OLD=target\r3-%RANDOM%-%RANDOM%"
mkdir "%OLD%" || exit /b 1
git archive --format=tar -o "%OLD%\src.tar" %BASE% || exit /b 1
tar -xf "%OLD%\src.tar" -C "%OLD%" || exit /b 1
cargo build --locked --profile tuned --manifest-path "%OLD%\Cargo.toml" --target-dir target\basis-build || exit /b 1
target\release\examples\vergleich.exe target\basis-build\tuned\gpuschlopf.exe target\release\gpuschlopf.exe
exit /b %errorlevel%
