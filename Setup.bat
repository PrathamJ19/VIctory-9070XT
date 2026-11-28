@echo off
rem VIctory setup for RX 6800: asks where your copy of the title is, where VIctory keeps
rem its cache and the title's data, and (optional) where AMD's FidelityFX upscaler DLL is.
rem It writes victory.toml in this folder. Run it again any time to change a folder.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\setup.ps1"
pause
