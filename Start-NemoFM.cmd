@echo off
cd /d "%~dp0"
if not exist "target\release\nemofm.exe" (
  echo Run scripts\build.ps1 first.
  pause
  exit /b 1
)
target\release\nemofm.exe
if errorlevel 1 pause
