@echo off
setlocal
cd /d "%~dp0"
if not defined ENGINE_PYTHON if exist ".venv\Scripts\python.exe" set "ENGINE_PYTHON=.venv\Scripts\python.exe"
if not defined ENGINE_PYTHON set "ENGINE_PYTHON=python.exe"
"%ENGINE_PYTHON%" -B "python\multiplay.py" play --worlds 20 --threads 4 --out "reports\last-interactive.json"
if errorlevel 1 pause
