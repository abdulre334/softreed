@echo off
rem SoftReed: the complete check on a real Windows. Double-click this file.
rem It needs no administrator and changes no protection of Windows. GUIDE.html says what each step does.
setlocal
cd /d "%~dp0"
title SoftReed VERSION: check on Windows
if not exist "files\softreed-VERSION-windows-x86_64-portable.zip" (
  echo Unpack the whole zip first: right-click it, then "Extract all". Then start this file in the new folder.
  goto end
)
if not exist work mkdir work
set "P=work\softreed-VERSION-windows-x86_64\reed.exe"
if not exist "%P%" (
  echo Unpacking the portable version...
  tar -xf "files\softreed-VERSION-windows-x86_64-portable.zip" -C work
)
if not exist "%P%" (
  echo The portable zip could not be unpacked. Right-click it in the folder "files", choose "Extract all" into the folder "work", then start this file again.
  goto end
)
"%P%" version > work\first.txt 2>&1
if not "%errorlevel%"=="0" goto blocked
type work\first.txt
"%P%" run --allow-read --allow-write --allow-env --allow-run --allow-serve --allow-net check\verify.reed
if exist SoftReed-Windows-Report.txt (
  clip < SoftReed-Windows-Report.txt 2>nul
  start "" notepad SoftReed-Windows-Report.txt
)
goto end

:blocked
echo.
echo Windows did not let reed.exe start. That is a result too, not your mistake. Do not switch off your protection.
(
  echo SoftReed VERSION on Windows: BLOCKED BY WINDOWS at the first start
  ver
  echo What Windows said:
  type work\first.txt
  echo Smart App Control, 0 off, 1 on, 2 trying out:
  reg query HKLM\SYSTEM\CurrentControlSet\Control\CI\Policy /v VerifiedAndReputablePolicyState 2^>^&1
) > SoftReed-Windows-Report.txt
type SoftReed-Windows-Report.txt
start "" notepad SoftReed-Windows-Report.txt

:end
echo.
echo You can close this window.
if not defined VERIFY_AUTO pause
