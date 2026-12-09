@echo off
title GTA VI - larp - Turkce - DLSS + AMD FSR kare uretimi
rem DLSS Kalite + AMD FSR 2x kare uretimi (her kartta calisir; bin\fsr).
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0..\araclar\Baslat.ps1" -FG fsr
echo.
echo Oyun kapandi. Gunlukler: %~dp0..\logs
pause
