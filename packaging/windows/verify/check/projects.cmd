@echo off
rem Makes every kind of project with the installed version and tries it. verify.reed reads what it prints.
setlocal
set "Path=%LOCALAPPDATA%\Programs\SoftReed;%Path%"
cd /d "%~dp0..\work"
if exist projects rmdir /s /q projects
mkdir projects
cd projects
echo == plain
reed new plain && cd plain && reed run && reed test && reed fmt --check && reed lint && cd ..
echo code %errorlevel%
cd /d "%~dp0..\work\projects"
echo == cli
reed new tool --cli && cd tool && reed run count README.md && reed test
echo code %errorlevel%
cd /d "%~dp0..\work\projects"
echo == lib
reed new pack --lib && cd pack && reed test
echo code %errorlevel%
cd /d "%~dp0..\work\projects"
echo == web
reed new page --web && cd page && reed test && reed build
echo code %errorlevel%
cd /d "%~dp0..\work\projects"
echo == api
reed new shop --api && cd shop && reed test
echo code %errorlevel%
cd /d "%~dp0..\work\projects"
echo == full
reed new full --full && cd full && reed test
echo code %errorlevel%
cd /d "%~dp0..\work\projects"
echo == files
reed new report --files && cd report && reed run shops report.md
echo code %errorlevel%
cd /d "%~dp0..\work\projects\plain"
echo == exe
reed build --exe && plain.exe
echo code %errorlevel%
