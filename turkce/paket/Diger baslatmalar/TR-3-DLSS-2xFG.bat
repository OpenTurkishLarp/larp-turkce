@echo off
title GTA VI - larp - Turkce - DLSS + 2x kare uretimi
rem DLSS Kalite + DLSS 2x kare uretimi (RTX 40/50 kendisi; RTX 20/30 bin\mods'taki modla).
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0..\araclar\Baslat.ps1" -FG 2x
echo.
echo Oyun kapandi. Gunlukler: %~dp0..\logs
pause
