@echo off
title GTA VI - larp - Turkce - Series X profili
rem Daha yuksek doku kalitesi (12 GB kartta akis butcesi 3000 MB ile).
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0..\araclar\Baslat.ps1" -Profil series-x
echo.
echo Oyun kapandi. Gunlukler: %~dp0..\logs
pause
