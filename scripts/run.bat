@echo off
rem Boots RustDroid with its screen and sound; see scripts\run.py.
where py >nul 2>nul && (py -3 "%~dp0run.py" %*) || (python "%~dp0run.py" %*)
