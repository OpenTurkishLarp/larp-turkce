@echo off
title GTA VI - larp - Turkce - DLSS + larp kare uretimi
rem DLSS + larp'in kendi kare uretimi (MVFG, her kartta calisir; RTX 20/30'da mod ve FSR'den sonra ucuncu secenek).
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0..\araclar\Baslat.ps1" -FG mvfg
echo.
echo Oyun kapandi. Gunlukler: %~dp0..\logs
pause
