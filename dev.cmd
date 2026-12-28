@echo off
rem FolderRemark one-command dev script: test / build / deploy / restart
rem Usage: dev.cmd [all^|main^|plugin^|test^|deploy^|help]
setlocal EnableExtensions
cd /d "%~dp0"

where rustc >nul 2>nul || set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"

set "MODE=%~1"
if "%MODE%"=="" set "MODE=all"

if /i "%MODE%"=="all" goto :all
if /i "%MODE%"=="main" goto :main
if /i "%MODE%"=="plugin" goto :plugin
if /i "%MODE%"=="test" goto :test
if /i "%MODE%"=="check" goto :check
if /i "%MODE%"=="deploy" goto :deploy
if /i "%MODE%"=="help" goto :help
echo Unknown mode: "%MODE%"
goto :help

:all
call :test_main
if errorlevel 1 exit /b 1
call :test_plugin
if errorlevel 1 exit /b 1
call :deploy_plugin
if errorlevel 1 exit /b 1
call :deploy_main
if errorlevel 1 exit /b 1
goto :done

:main
call :test_main
if errorlevel 1 exit /b 1
call :deploy_main
if errorlevel 1 exit /b 1
goto :done

:plugin
call :test_plugin
if errorlevel 1 exit /b 1
call :deploy_plugin
if errorlevel 1 exit /b 1
goto :done

:test
call :test_main
if errorlevel 1 exit /b 1
call :test_plugin
if errorlevel 1 exit /b 1
goto :done

:check
echo [dev] standards check ...
call "%~dp0源码\check.cmd"
exit /b %ERRORLEVEL%

:deploy
call :deploy_plugin
if errorlevel 1 exit /b 1
call :deploy_main
if errorlevel 1 exit /b 1
goto :done

:test_main
echo [dev] test main ...
call "%~dp0源码\test.cmd"
exit /b %ERRORLEVEL%

:test_plugin
echo [dev] test plugin ...
call "%~dp0插件\ArkeNoteHint\test.cmd"
exit /b %ERRORLEVEL%

:deploy_main
echo [dev] build main ...
call "%~dp0源码\build.cmd"
if errorlevel 1 exit /b 1
if not exist "%~dp0源码\FolderRemark.exe" (
  echo [dev] main exe missing after build
  exit /b 1
)
echo [dev] deploy main ...
taskkill /IM FolderRemark.exe /F >nul 2>nul
ping -n 2 127.0.0.1 >nul
copy /Y "%~dp0源码\FolderRemark.exe" "%~dp0应用\FolderRemark.exe" >nul 2>nul
if not errorlevel 1 goto :copy_main_ok
rem Target locked by a lingering/terminating process: rename old exe on the SAME drive (cross-drive move fails on locked exe).
rem Never leave .old.exe inside 应用 (looks like a second launcher to users).
if not exist "%~d0\FolderRemarkDeployStash" md "%~d0\FolderRemarkDeployStash" >nul 2>nul
del /q "%~d0\FolderRemarkDeployStash\FolderRemark_old_*.exe" >nul 2>nul
echo [dev] target busy, moving old exe aside ...
set "MOVE_TRY=0"
:move_old_retry
if not exist "%~dp0应用\FolderRemark.exe" goto :copy_after_move
set /a MOVE_TRY+=1
if %MOVE_TRY% GTR 8 goto :copy_main_failed
move /Y "%~dp0应用\FolderRemark.exe" "%~d0\FolderRemarkDeployStash\FolderRemark_old_%RANDOM%_%RANDOM%.exe" >nul 2>nul
if errorlevel 1 goto :move_old_retry
:copy_after_move
copy /Y "%~dp0源码\FolderRemark.exe" "%~dp0应用\FolderRemark.exe" >nul 2>nul
if errorlevel 1 goto :copy_main_failed
:copy_main_ok
del /q "%~dp0源码\FolderRemark.exe" >nul 2>nul
powershell -NoProfile -Command "Start-Process -FilePath '%~dp0应用\FolderRemark.exe' -ArgumentList '--startup'"
exit /b 0

:copy_main_failed
echo [dev] copy main exe FAILED: target is locked and cannot be moved aside
exit /b 1

:deploy_plugin
echo [dev] stop plugin ...
if exist "%~dp0插件\ArkeNoteHint\ArkeNoteHint.exe" start "" /wait "%~dp0插件\ArkeNoteHint\ArkeNoteHint.exe" --quit
taskkill /IM ArkeNoteHint.exe /F >nul 2>nul
powershell -NoProfile -Command "for($i=0;$i -lt 60;$i++){ if(-not (Get-Process -Name ArkeNoteHint -ErrorAction SilentlyContinue)){ break }; Start-Sleep -Milliseconds 250 }"
echo [dev] build plugin ...
call "%~dp0插件\ArkeNoteHint\build.cmd"
if errorlevel 1 exit /b 1
echo [dev] start plugin ...
powershell -NoProfile -Command "Start-Process -FilePath '%~dp0插件\ArkeNoteHint\ArkeNoteHint.exe'"
exit /b 0

:done
echo [dev] done.
exit /b 0

:help
echo Usage: dev.cmd [all^|main^|plugin^|test^|check^|deploy]
echo   all     test + build + deploy + restart main and plugin (default)
echo   main    test + build + deploy + restart main only
echo   plugin  test + build + deploy + restart ArkeNoteHint only
echo   test    run both unit test suites only
echo   check   standards gate (no build/deploy)
echo   deploy  build + deploy + restart both without tests
exit /b 0