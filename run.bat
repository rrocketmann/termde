@echo off
title TermDE
cd /d "%~dp0"
mode con: cols=120 lines=40 >nul 2>&1
if not exist "target\debug\termde.exe" (
  echo Building TermDE...
  cargo build
)
"target\debug\termde.exe"
echo.
echo TermDE closed. Exit code %ERRORLEVEL%
if exist termde.log type termde.log
pause
