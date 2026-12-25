@echo off
setlocal
cd /d "%~dp0.."
set "OLD=target\leitung-%RANDOM%-%RANDOM%"
mkdir "%OLD%" || exit /b 1
set "REF=95d311634076750b4f72dca3a31060d8d5ba10ed"
echo Referenz r17 %REF%
git archive --format=tar -o "%OLD%\src.tar" %REF% || exit /b 1
tar -xf "%OLD%\src.tar" -C "%OLD%" || exit /b 1
copy /y tests\leitung.rs "%OLD%\tests\leitung.rs" >nul || exit /b 1
copy /y src\ledger\platz\stunde.rs "%OLD%\src\ledger\platz\stunde.rs" >nul || exit /b 1
echo Stundensimulation r17
cargo test --release --locked --manifest-path "%OLD%\Cargo.toml" --target-dir target\ab-leitung --lib stundenvergleich -- --nocapture || exit /b 1
echo Stundensimulation r18
cargo test --release --locked --lib stundenvergleich -- --nocapture || exit /b 1
for %%V in (r17 r18 r18 r17) do (
  echo Leitung %%V
  if "%%V"=="r17" (
    cargo test --release --locked --manifest-path "%OLD%\Cargo.toml" --target-dir target\ab-leitung --test leitung -- --ignored --nocapture || exit /b 1
  ) else (
    cargo test --release --locked --test leitung -- --ignored --nocapture || exit /b 1
  )
)
exit /b 0
