@echo off
title GTA VI - larp - English
rem Ingilizce metin; ayarlar ekran kartina ve ekrana gore kendiliginden secilir.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0..\araclar\Baslat.ps1" -Dil en
echo.
echo Oyun kapandi. Gunlukler: %~dp0..\logs
pause
