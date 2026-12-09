@echo off
title GTA VI - larp - English - native
rem No DLSS, render at screen size. No frame generation.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0..\araclar\Baslat.ps1" -Dil en -Olcek native
echo.
echo Oyun kapandi. Gunlukler: %~dp0..\logs
pause
