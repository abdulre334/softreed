@echo off
rem Grades everything in the folder "answers" and opens the results.
cd /d "%~dp0"
reed run --allow-read=. --allow-write=. --allow-run=reed grade.reed
if exist RESULTS.md start "" notepad RESULTS.md
pause
