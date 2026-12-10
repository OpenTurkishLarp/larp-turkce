@echo off
title GTA VI - larp - Turkce
rem Eski usul (baslatici penceresi olmadan): ayarlar her acilista karta ve ekrana gore secilir, F10 ayarlarinin ustune yazilir.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0..\araclar\Baslat.ps1" 
echo.
echo Oyun kapandi. Gunlukler: %~dp0..\logs
pause
