@echo off
title GTA VI - larp - English - DLSS + 2x frame generation
rem DLSS Quality + DLSS 2x frame generation (RTX 40/50 only).
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0..\araclar\Baslat.ps1" -Dil en -FG 2x
echo.
echo Oyun kapandi. Gunlukler: %~dp0..\logs
pause
