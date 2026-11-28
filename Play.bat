@echo off
rem Starts the title with the RX 6800 profile (README.md, "How to run it"):
rem ray tracing off (its shaders skipped), renderer patches on, 1920x1080 output.
rem FSR 3.1 Performance; Setup.bat must have the FidelityFX provider configured.
rem Set VICTORY_OUTPUT below to your screen: 1920x1080, 2560x1440 or 3840x2160.
rem Run Setup.bat first, and build once (README.md, "Build").
rem Each run logs to the logs folder in your data folder.
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -Command "& '%~dp0scripts\play.ps1' -Console series-x -SkipRt -Precache -Fsr performance -FsrVersion 3.1.6 -More @{ VICTORY_PORT_CONSTANTS='1'; VICTORY_PORT_DESCRIPTORS='1'; VICTORY_PORT_CBV='1'; VICTORY_PORT_GUARD='1'; VICTORY_PORT_JOURNAL='1'; VICTORY_PORT_WIDE='1'; VICTORY_INPLACE='2'; VICTORY_PIPELINE_BOOK='1'; VICTORY_PORT_CONSTANTS_ORDER_RUNS='1'; VICTORY_PORT_COPIES='1'; VICTORY_PORT_DESCRIPTORS_CHECK='1024'; VICTORY_PORT_DESCRIPTORS_EVERY='1'; VICTORY_GUARD_HOT='100'; VICTORY_REAPER='1'; VICTORY_JOIN_BARRIERS='1'; VICTORY_MAKE_ASIDE='1'; VICTORY_TEXTURE_LOOK_MS='500'; VICTORY_OUTPUT='1920x1080'; VICTORY_RENDER_SCALE='0.85' }"
pause
