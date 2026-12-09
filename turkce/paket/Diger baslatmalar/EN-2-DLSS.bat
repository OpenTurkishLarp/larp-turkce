@echo off
title GTA VI - larp - English - DLSS, no frame generation
rem DLSS Quality, frame generation off.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0..\araclar\Baslat.ps1" -Dil en -FG off
echo.
echo Oyun kapandi. Gunlukler: %~dp0..\logs
pause
