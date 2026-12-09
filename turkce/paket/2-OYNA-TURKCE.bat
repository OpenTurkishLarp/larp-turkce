@echo off
title GTA VI - larp - Turkce
rem Ayarlar ekran kartina ve ekrana gore kendiliginden secilir.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0araclar\Baslat.ps1" 
echo.
echo Oyun kapandi. Gunlukler: %~dp0logs
pause
