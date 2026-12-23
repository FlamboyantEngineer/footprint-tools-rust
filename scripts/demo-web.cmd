@echo off
cd /d "%~dp0.." || exit /b 1
python -B scripts\package.py %* || exit /b 1
start "" http://localhost:8000
python -m http.server 8000 -d dist\web
