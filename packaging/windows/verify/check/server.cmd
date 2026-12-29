@echo off
title Press Ctrl+C in this window
echo This is a small SoftReed server. Click into this window and press Ctrl+C once.
echo If Windows asks "Terminate batch job (Y/N)?", type N and press Enter.
echo.
"%LOCALAPPDATA%\Programs\SoftReed\reed.exe" run --allow-serve "%~dp0small.reed"
echo.
echo Now close this window and go back to the other one.
pause
