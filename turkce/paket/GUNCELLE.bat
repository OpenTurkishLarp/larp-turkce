@echo off
title GTA VI - larp Turkce - guncelleme
rem Yeni paketi eski kurulumun DISINDA bir klasore cikar, sonra bu dosyaya cift tikla:
rem eski kurulumu bulur, kayitlara (data) dokunmadan gunceller.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0araclar\Guncelle.ps1"
pause
