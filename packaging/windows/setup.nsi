; The installer for Windows, for one person and without an administrator.
;   makensis -DVERSION=1.0.0-rc.8 -DFILES=folder-with-reed.exe -DOUT=setup.exe setup.nsi
; Why NSIS: docs/adr/0032-distribution.md. The new reed.exe checks itself and puts itself in
; place (`reed upgrade --into`), so installer, install.cmd and `reed upgrade` do the same.
Unicode true
ManifestDPIAware true
ManifestSupportedOS all
RequestExecutionLevel user
SetCompressor /SOLID lzma
!include MUI2.nsh
!include LogicLib.nsh
!include x64.nsh
!include WinVer.nsh

Name "SoftReed ${VERSION}"
OutFile "${OUT}"
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\SoftReed"
BrandingText "SoftReed ${VERSION}"
SetFont "Segoe UI" 9
VIProductVersion "${NUMBERS}"
VIAddVersionKey ProductName "SoftReed"
VIAddVersionKey ProductVersion "${VERSION}"
VIAddVersionKey FileVersion "${VERSION}"
VIAddVersionKey FileDescription "Installer of the programming language SoftReed"
VIAddVersionKey LegalCopyright "MIT or Apache-2.0"

!define MUI_ICON "${__FILEDIR__}/../../brand/softreed.ico"
!define MUI_UNICON "${__FILEDIR__}/../../brand/softreed.ico"
!define MUI_WELCOMEFINISHPAGE_BITMAP "${__FILEDIR__}/wizard.bmp"
!define MUI_UNWELCOMEFINISHPAGE_BITMAP "${__FILEDIR__}/wizard.bmp"
!define MUI_WELCOMEFINISHPAGE_BITMAP_STRETCH AspectFitHeight
!define MUI_WELCOMEPAGE_TITLE "Install SoftReed ${VERSION}"
!define MUI_WELCOMEPAGE_TEXT "$Welcome"
!define MUI_COMPONENTSPAGE_SMALLDESC
!define MUI_FINISHPAGE_TITLE "SoftReed is installed"
!define MUI_FINISHPAGE_TEXT_LARGE
!define MUI_FINISHPAGE_TEXT "Open a NEW terminal, because the ones that are open do not know reed yet, and type:$\r$\n$\r$\n    reed new myapp$\r$\n    cd myapp$\r$\n    reed run$\r$\n$\r$\nThe same is true for VS Code: start it again.$\r$\nIf something does not work, type:  reed doctor"
!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_TEXT "Open the documents"
!define MUI_FINISHPAGE_RUN_FUNCTION OpenDocuments
!define MUI_FINISHPAGE_NOREBOOTSUPPORT
Var Welcome

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Function OpenDocuments
  ExecShell open "$INSTDIR\docs\README.html"
FunctionEnd

; Adds a folder to the Path of the account, or takes it out. $R0: the folder, $R1: "add" or "remove".
; $R2 is empty afterwards, or says what went wrong. The text stays in memory of our own,
; because variables of NSIS hold only 1024 characters and would cut a long Path off. Names
; like %JAVA_HOME% and the kind of the value stay as they are.
!macro EDIT_PATH UN
Function ${UN}EditPath
  StrCpy $R2 "the Path cannot be read"
  System::Call 'advapi32::RegCreateKeyExW(p 0x80000001, w "Environment", i 0, p 0, i 0, i 0x2001F, p 0, *p .r1, p 0) i .r0'
  ${If} $0 <> 0
    Return
  ${EndIf}
  ; $1 key, $2 kind, $3 size in bytes, $4 our copy, $5 length of the folder
  System::Call 'advapi32::RegQueryValueExW(p r1, w "Path", p 0, *i .r2, p 0, *i 0 r3) i .r0'
  ${If} $0 = 2
    StrCpy $2 2
    StrCpy $3 0
  ${ElseIf} $0 <> 0
    Goto close
  ${ElseIf} $2 <> 1
  ${AndIf} $2 <> 2
    Goto close
  ${EndIf}
  StrLen $5 $R0
  IntOp $6 $5 * 2
  IntOp $6 $6 + $3
  IntOp $6 $6 + 16
  System::Alloc $6
  Pop $4
  ${If} $4 = 0
    Goto close
  ${EndIf}
  ${If} $3 > 0
    System::Call 'advapi32::RegQueryValueExW(p r1, w "Path", p 0, p 0, p r4, *i r3) i .r0'
    ${If} $0 <> 0
      Goto free
    ${EndIf}
  ${EndIf}
  StrCpy $R2 ""
  StrCpy $R3 0 ; is it there?
  StrCpy $7 $4
  look:
    System::Call 'shlwapi::StrStrIW(p r7, w R0) p .r7'
    ${If} $7 <> 0
      ; A whole entry stands between two `;` or at an end. It may end with `\`.
      StrCpy $8 59
      ${If} $7 <> $4
        IntOp $9 $7 - 2
        System::Call '*$9(&i2 .r8)'
      ${EndIf}
      IntOp $9 $5 * 2
      IntOp $9 $9 + $7
      System::Call '*$9(&i2 .r6)'
      ${If} $6 = 92
        IntOp $9 $9 + 2
        System::Call '*$9(&i2 .r6)'
      ${EndIf}
      ${If} $8 = 59
        ${If} $6 = 59
        ${OrIf} $6 = 0
          StrCpy $R3 1
          ${If} $R1 == "add"
            Goto free
          ${EndIf}
          ; Take it out together with one `;`.
          ${If} $6 = 59
            IntOp $9 $9 + 2
          ${ElseIf} $7 <> $4
            IntOp $7 $7 - 2
          ${EndIf}
          System::Call 'kernel32::lstrlenW(p r9) i .r6'
          IntOp $6 $6 + 1
          IntOp $6 $6 * 2
          System::Call 'kernel32::RtlMoveMemory(p r7, p r9, i r6)'
          Goto look
        ${EndIf}
      ${EndIf}
      IntOp $7 $7 + 2
      Goto look
    ${EndIf}
  ${If} $R1 == "remove"
  ${AndIf} $R3 = 0
    Goto free
  ${EndIf}
  ${If} $R1 == "add"
    System::Call 'kernel32::lstrlenW(p r4) i .r6'
    ${If} $6 > 0
      IntOp $9 $6 * 2
      IntOp $9 $9 + $4
      IntOp $9 $9 - 2
      System::Call '*$9(&i2 .r8)'
      ${If} $8 <> 59
        System::Call 'kernel32::lstrcatW(p r4, w ";")'
      ${EndIf}
    ${EndIf}
    System::Call 'kernel32::lstrcatW(p r4, w R0)'
  ${EndIf}
  System::Call 'kernel32::lstrlenW(p r4) i .r6'
  IntOp $6 $6 + 1
  IntOp $6 $6 * 2
  System::Call 'advapi32::RegSetValueExW(p r1, w "Path", i 0, i r2, p r4, i r6) i .r0'
  ${If} $0 <> 0
    StrCpy $R2 "the Path cannot be changed"
  ${EndIf}
  free:
    System::Free $4
  close:
    System::Call 'advapi32::RegCloseKey(p r1)'
  ; New terminals read the Path again.
  SendMessage ${HWND_BROADCAST} ${WM_SETTINGCHANGE} 0 "STR:Environment" /TIMEOUT=3000
FunctionEnd
!macroend
!insertmacro EDIT_PATH ""
!insertmacro EDIT_PATH "un."

Section "SoftReed" MAIN
  SectionIn RO
  SetDetailsPrint both
  InitPluginsDir
  SetOutPath "$PLUGINSDIR\new"
  File "${FILES}/reed.exe"
  File "${FILES}/releases.txt"
  SetOutPath "$INSTDIR"
  DetailPrint "Checking SoftReed ${VERSION} on this computer..."
  nsExec::ExecToStack '"$PLUGINSDIR\new\reed.exe" upgrade "$PLUGINSDIR\new" "--into=$INSTDIR"'
  Pop $0
  Pop $1
  ${If} $0 == "error"
    StrCpy $1 "Windows did not let reed.exe start. A virus scanner or a rule of this computer may block it, because the file is not signed. See docs\install.html, Troubleshooting."
  ${EndIf}
  ${If} $0 != 0
    DetailPrint "$1"
    MessageBox MB_OK|MB_ICONSTOP "SoftReed was not installed. What was here before still works.$\r$\n$\r$\n$1" /SD IDOK
    SetErrorLevel 2
    Abort "Not installed."
  ${EndIf}
  DetailPrint "$1"

  ; The documents belong to the version. Nothing of yours is in this folder.
  RMDir /r "$INSTDIR\docs"
  SetOutPath "$INSTDIR\docs"
  File /r "${FILES}/offline/*"
  SetOutPath "$INSTDIR"
  File "${__FILEDIR__}/../../brand/file-icon.ico"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  ; Only the icon and the name of .reed files. What opens them stays your choice.
  WriteRegStr HKCU "Software\Classes\.reed" "" "SoftReed.File"
  WriteRegStr HKCU "Software\Classes\SoftReed.File" "" "SoftReed program"
  WriteRegStr HKCU "Software\Classes\SoftReed.File\DefaultIcon" "" '"$INSTDIR\file-icon.ico"'
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'

  WriteRegStr HKCU "${KEY}" DisplayName "SoftReed"
  WriteRegStr HKCU "${KEY}" DisplayVersion "${VERSION}"
  WriteRegStr HKCU "${KEY}" Publisher "ARSoft Labs"
  WriteRegStr HKCU "${KEY}" DisplayIcon '"$INSTDIR\file-icon.ico"'
  WriteRegStr HKCU "${KEY}" InstallLocation "$INSTDIR"
  WriteRegStr HKCU "${KEY}" UninstallString '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${KEY}" QuietUninstallString '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${KEY}" NoModify 1
  WriteRegDWORD HKCU "${KEY}" NoRepair 1
  SectionGetSize ${MAIN} $0
  WriteRegDWORD HKCU "${KEY}" EstimatedSize $0
  CreateShortcut "$SMPROGRAMS\SoftReed documents.lnk" "$INSTDIR\docs\README.html" "" "$INSTDIR\file-icon.ico"

  StrCpy $R0 "$INSTDIR"
  StrCpy $R1 "add"
  Call EditPath
  ${If} $R2 != ""
    DetailPrint "Warning: $R2"
    MessageBox MB_OK|MB_ICONEXCLAMATION "SoftReed is installed, but $R2.$\r$\n$\r$\nAdd this folder yourself, under 'Edit environment variables for your account' > Path:$\r$\n$INSTDIR" /SD IDOK
  ${EndIf}
SectionEnd

Section /o "Extension for VS Code" VSCODE
  DetailPrint "Installing the extension for VS Code..."
  nsExec::ExecToStack '"$INSTDIR\reed.exe" vscode'
  Pop $0
  Pop $1
  DetailPrint "$1"
  ${If} $0 != 0
    MessageBox MB_OK|MB_ICONEXCLAMATION "SoftReed is installed, but the extension for VS Code is not. Later you can type:  reed vscode$\r$\n$\r$\n$1" /SD IDOK
  ${EndIf}
SectionEnd

LangString TEXT_MAIN ${LANG_ENGLISH} "The program reed with compiler, runtime, library, debugger, templates, and the documents. Adds it to your Path."
LangString TEXT_VSCODE ${LANG_ENGLISH} "Colors, errors, completion, debugger and tests in VS Code. Needs VS Code."
!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${MAIN} $(TEXT_MAIN)
  !insertmacro MUI_DESCRIPTION_TEXT ${VSCODE} $(TEXT_VSCODE)
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Function .onInit
  ; One fixed place, so that removing it can never touch other files.
  StrCpy $INSTDIR "$LOCALAPPDATA\Programs\SoftReed"
  ${IfNot} ${RunningX64}
    MessageBox MB_OK|MB_ICONSTOP "SoftReed needs a 64-bit Windows." /SD IDOK
    SetErrorLevel 3
    Quit
  ${EndIf}
  ${IfNot} ${AtLeastWin10}
    MessageBox MB_OK|MB_ICONSTOP "SoftReed needs Windows 10 or 11." /SD IDOK
    SetErrorLevel 3
    Quit
  ${EndIf}
  ${If} ${IsNativeARM64}
    MessageBox MB_OK|MB_ICONINFORMATION "This computer has an ARM processor. SoftReed is made for Intel and AMD; Windows 11 can run it with its emulation, Windows 10 cannot. Nobody has tried it yet." /SD IDOK
  ${EndIf}
  ; Offered only if VS Code is here.
  ${If} ${FileExists} "$LOCALAPPDATA\Programs\Microsoft VS Code\bin\code.cmd"
  ${OrIf} ${FileExists} "$PROGRAMFILES64\Microsoft VS Code\bin\code.cmd"
    !insertmacro SelectSection ${VSCODE}
  ${EndIf}
  StrCpy $Welcome "This puts SoftReed on this computer, for your account only. No administrator and no other programming language is needed.$\r$\n$\r$\nIt works without the internet, sends nothing, and never touches your projects."
  ${If} ${FileExists} "$INSTDIR\reed.exe"
    nsExec::ExecToStack '"$INSTDIR\reed.exe" version'
    Pop $0
    Pop $1
    ${If} $0 = 0
      StrCpy $Welcome "Here is already:  $1$\r$\nIt will be replaced by ${VERSION}, but only if the new version works on this computer. The old one stays in reserve; this brings it back:$\r$\n$\r$\n    reed upgrade --back$\r$\n$\r$\nYour projects are not touched."
    ${EndIf}
  ${EndIf}
FunctionEnd

Section Uninstall
  again:
  Delete "$INSTDIR\reed.exe"
  ${If} ${FileExists} "$INSTDIR\reed.exe"
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "reed.exe is in use. Close VS Code and every program made with SoftReed, then try again." /SD IDCANCEL IDRETRY again
    SetErrorLevel 2
    Abort "Not removed."
  ${EndIf}
  ; Only what the installer and reed itself have put there.
  Delete "$INSTDIR\reed.old-*"
  Delete "$INSTDIR\reed.new-*"
  Delete "$INSTDIR\file-icon.ico"
  RMDir /r "$INSTDIR\docs"
  RMDir /r "$INSTDIR\versions"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  RMDir /r "$LOCALAPPDATA\SoftReed\cache\packages"
  RMDir "$LOCALAPPDATA\SoftReed\cache"
  RMDir "$LOCALAPPDATA\SoftReed"
  Delete "$SMPROGRAMS\SoftReed documents.lnk"
  DeleteRegKey HKCU "${KEY}"
  ReadRegStr $0 HKCU "Software\Classes\.reed" ""
  ${If} $0 == "SoftReed.File"
    DeleteRegKey HKCU "Software\Classes\.reed"
  ${EndIf}
  DeleteRegKey HKCU "Software\Classes\SoftReed.File"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
  StrCpy $R0 "$INSTDIR"
  StrCpy $R1 "remove"
  Call un.EditPath
  ${If} $R2 != ""
    DetailPrint "Warning: $R2"
  ${EndIf}
SectionEnd

Function un.onInit
  StrCpy $INSTDIR "$LOCALAPPDATA\Programs\SoftReed"
FunctionEnd
