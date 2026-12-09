@echo off
title GTA VI - larp Turkce - geri al
rem data.rpf'yi yedekten (data.rpf.orijinal) geri koyar; istersen NVIDIA ayarini da kaldirir.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0araclar\Kurulum.ps1" -GeriAl
pause
