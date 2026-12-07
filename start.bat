@echo off
rem PandaEntus startup script sample (Windows). Put this file in the bot folder.
chcp 65001 > nul
cd /d "%~dp0"

rem Apply a newly built executable placed as pandaentus.exe.new (a running exe cannot be replaced on Windows)
if exist "pandaentus.exe.new" move /y "pandaentus.exe.new" "pandaentus.exe" > nul

"%~dp0pandaentus.exe"
