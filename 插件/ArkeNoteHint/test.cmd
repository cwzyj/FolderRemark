@echo off
rem Run ArkeNoteHint unit tests with rustc --test (zero crates)
setlocal
cd /d "%~dp0"
where rustc >nul 2>nul || set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
rustc --edition 2021 --test -C linker=rust-lld -C target-feature=+crt-static -C opt-level=1 ArkeNoteHint.rs -o plug_test.exe
if errorlevel 1 (
  echo Plugin test build FAILED
  exit /b 1
)
plug_test.exe
set "R=%ERRORLEVEL%"
del /q plug_test.exe plug_test.pdb 2>nul
exit /b %R%