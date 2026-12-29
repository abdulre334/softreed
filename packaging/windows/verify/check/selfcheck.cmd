@echo off
rem Runs self-check.cmd of the portable version, without waiting for a key at the end.
cd /d "%~dp0..\work\softreed-VERSION-windows-x86_64"
call self-check.cmd < nul
