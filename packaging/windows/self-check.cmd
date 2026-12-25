@echo off
rem Tries SoftReed on this computer: commands, files, HTTPS, a server, a database and Chrome.
rem It writes only below this folder, starts reed.exe and Chrome, and asks example.com and badssl.com once each.
cd /d "%~dp0"
set "SELF_CHECK_FOLDER=%~dp0self-check-files"
rem What an earlier check left behind.
if exist "%SELF_CHECK_FOLDER%" rmdir /s /q "%SELF_CHECK_FOLDER%"
reed.exe run --allow-read --allow-write=. --allow-env --allow-run --allow-net --allow-serve self-check\check.reed
echo.
echo The result is in self-check.txt
pause
