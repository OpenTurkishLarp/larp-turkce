@echo off
title GTA VI - larp - Turkce - Series S profili
rem Daha az ekran karti bellegi: oyun cokerse ya da surerken cok takilirsa bunu dene.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0..\araclar\Baslat.ps1" -Profil series-s
echo.
echo Oyun kapandi. Gunlukler: %~dp0..\logs
pause
