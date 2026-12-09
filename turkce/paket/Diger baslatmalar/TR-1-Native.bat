@echo off
title GTA VI - larp - Turkce - olceklemesiz
rem DLSS yok, ekran boyunda cizim (agir; guclu kart ister). Kare uretimi olmaz.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0..\araclar\Baslat.ps1" -Olcek native
echo.
echo Oyun kapandi. Gunlukler: %~dp0..\logs
pause
