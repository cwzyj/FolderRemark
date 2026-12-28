@echo off
rem FolderRemark standards gate: line budget, unwrap, config boundary, app whitelist, rustc -D warnings, clippy ratchet
setlocal
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0check_standards.ps1" %*
exit /b %ERRORLEVEL%