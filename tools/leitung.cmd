@echo off
setlocal
cd /d "%~dp0.."
set "OLD=target\leitung-%RANDOM%-%RANDOM%"
mkdir "%OLD%" || exit /b 1
git archive --format=tar -o "%OLD%\src.tar" effef214b21c3fc1b1af98bd0df4e7190434c5b5 || exit /b 1
tar -xf "%OLD%\src.tar" -C "%OLD%" || exit /b 1
copy /y tests\leitung.rs "%OLD%\tests\leitung.rs" >nul || exit /b 1
for %%V in (PR1 r12 r12 PR1) do (
  echo Leitung %%V
  if "%%V"=="PR1" (
    cargo test --release --locked --manifest-path "%OLD%\Cargo.toml" --target-dir target\ab-leitung --test leitung -- --ignored --nocapture || exit /b 1
  ) else (
    cargo test --release --locked --test leitung -- --ignored --nocapture || exit /b 1
  )
)
exit /b 0
