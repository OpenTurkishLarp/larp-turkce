@echo off
title GTA VI - larp - Turkce - RTX 20/30 DLSS kare uretimi (mod)
rem RTX 20/30: DLSS kare uretimi modu (bin\mods, NVIDIA surucusu R580+); olmazsa FSR. Otomatik secimde de bu calisir.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0..\araclar\Baslat.ps1" -FG rtx2030
echo.
echo Oyun kapandi. Gunlukler: %~dp0..\logs
pause
