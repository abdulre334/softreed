@echo off
rem Installs SoftReed for the current user. No administrator needed. "install.cmd remove" undoes it.
setlocal
set "SOFTREED_DIR=%LOCALAPPDATA%\Programs\SoftReed"
if /i "%~1"=="remove" goto remove

if not exist "%~dp0reed.exe" (
  echo reed.exe is not next to this file. Unpack the whole zip first.
  goto failed
)
if not exist "%SOFTREED_DIR%" mkdir "%SOFTREED_DIR%"
copy /y "%~dp0reed.exe" "%SOFTREED_DIR%\reed.exe" >nul
if errorlevel 1 (
  echo reed.exe could not be copied to "%SOFTREED_DIR%"
  echo If SoftReed is already installed, it may be running: close VS Code and every program made with it, and try again.
  goto failed
)
"%SOFTREED_DIR%\reed.exe" version
if errorlevel 1 (
  echo Windows did not let reed.exe start. A virus scanner may have stopped it.
  goto failed
)
copy /y "%~dp0file-icon.ico" "%SOFTREED_DIR%\file-icon.ico" >nul
if errorlevel 1 goto failed

rem Only the icon and the name of .reed files. What opens them stays your choice.
reg add "HKCU\Software\Classes\.reed" /ve /d "SoftReed.File" /f >nul
reg add "HKCU\Software\Classes\SoftReed.File" /ve /d "SoftReed program" /f >nul
reg add "HKCU\Software\Classes\SoftReed.File\DefaultIcon" /ve /d "\"%SOFTREED_DIR%\file-icon.ico\"" /f >nul

rem The Path of the account is read and written without replacing the %%NAMES%% in it. The last line tells Windows.
powershell -NoProfile -Command "$ErrorActionPreference='Stop'; $d=$env:SOFTREED_DIR; $k=[Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment',$true); $p=[string]$k.GetValue('Path','','DoNotExpandEnvironmentNames'); $rest=@($p -split ';' | Where-Object { $_ -and $_ -ne $d }); $k.SetValue('Path',((@($d)+$rest) -join ';'),'ExpandString'); [Environment]::SetEnvironmentVariable('SOFTREED_SETUP',$null,'User')"
if errorlevel 1 (
  echo reed.exe is installed, but the Path could not be changed. Add this folder yourself:
  echo   "%SOFTREED_DIR%"
  pause
  exit /b 1
)
echo.
echo Installed in %SOFTREED_DIR%
echo Open a NEW terminal and type:  reed version
pause
exit /b 0

:remove
powershell -NoProfile -Command "$ErrorActionPreference='Stop'; $d=$env:SOFTREED_DIR; $k=[Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment',$true); $p=[string]$k.GetValue('Path','','DoNotExpandEnvironmentNames'); $k.SetValue('Path',(@($p -split ';' | Where-Object { $_ -and $_ -ne $d }) -join ';'),'ExpandString'); [Environment]::SetEnvironmentVariable('SOFTREED_SETUP',$null,'User')"
reg delete "HKCU\Software\Classes\.reed" /f >nul 2>nul
reg delete "HKCU\Software\Classes\SoftReed.File" /f >nul 2>nul
if exist "%SOFTREED_DIR%\reed.exe" del "%SOFTREED_DIR%\reed.exe"
if exist "%SOFTREED_DIR%\file-icon.ico" del "%SOFTREED_DIR%\file-icon.ico"
if exist "%SOFTREED_DIR%" rmdir "%SOFTREED_DIR%"
rem The cache of packages, the only other thing that reed keeps.
if exist "%LOCALAPPDATA%\SoftReed\cache\packages" rmdir /s /q "%LOCALAPPDATA%\SoftReed\cache\packages"
if exist "%LOCALAPPDATA%\SoftReed\cache" rmdir "%LOCALAPPDATA%\SoftReed\cache" 2>nul
if exist "%LOCALAPPDATA%\SoftReed" rmdir "%LOCALAPPDATA%\SoftReed" 2>nul
echo Removed.
pause
exit /b 0

:failed
echo Not installed.
pause
exit /b 1
