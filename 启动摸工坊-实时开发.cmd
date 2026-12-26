@echo off
setlocal
cd /d "%~dp0"
set PYTHONUTF8=1
set PYTHONDONTWRITEBYTECODE=1
py -3 -B tools\live_dev.py
if errorlevel 1 pause
