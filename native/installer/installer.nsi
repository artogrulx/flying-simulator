; Installer for the native Flying Simulator. Built with: makensis -DVERSION=1.0.0 -DEXE=path\to\FlyingSimulator.exe -DOUT=path\to\Setup.exe installer.nsi
Unicode true
!include "MUI2.nsh"
!include "FileFunc.nsh"
!include "LogicLib.nsh"

!ifndef VERSION
  !define VERSION "1.0.0"
!endif
!define APP "Flying Simulator"
!define EXENAME "FlyingSimulator.exe"
!define REG_UNINST "Software\Microsoft\Windows\CurrentVersion\Uninstall\FlyingSimulatorNative"
!define ART "${__FILEDIR__}/../../desktop/build"

Name "${APP}"
OutFile "${OUT}"
BrandingText "${APP} ${VERSION}"
; no administrator needed: it installs for the person who runs it, like a browser does
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\Flying Simulator"
InstallDirRegKey HKCU "Software\FlyingSimulatorNative" "InstallDir"
SetCompressor /SOLID lzma
SetCompressorDictSize 32

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${APP}"
VIAddVersionKey "FileDescription" "${APP} setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Flying Simulator"

!define MUI_ICON "${ART}/icon.ico"
!define MUI_UNICON "${ART}/icon.ico"
!define MUI_ABORTWARNING
!define MUI_WELCOMEFINISHPAGE_BITMAP "${ART}/installerSidebar.bmp"
!define MUI_UNWELCOMEFINISHPAGE_BITMAP "${ART}/uninstallerSidebar.bmp"
!define MUI_HEADERIMAGE
!define MUI_HEADERIMAGE_BITMAP "${ART}/installerHeader.bmp"
!define MUI_WELCOMEPAGE_TITLE "Welcome to ${APP}"
!define MUI_WELCOMEPAGE_TEXT "This installs ${APP} ${VERSION}, a native flight simulator for Windows that uses your graphics card through DirectX 12.$\r$\n$\r$\nIt keeps itself up to date, like your browser does.$\r$\n$\r$\nClick Next to choose where it goes."
!define MUI_DIRECTORYPAGE_TEXT_TOP "${APP} will be installed in the folder below. To install somewhere else, click Browse and pick another folder. About 60 MB is needed here; the map pictures it downloads while you fly are kept in your user folder."
!define MUI_FINISHPAGE_RUN "$INSTDIR\${EXENAME}"
!define MUI_FINISHPAGE_RUN_TEXT "Start ${APP} now"
!define MUI_FINISHPAGE_SHOWREADME ""
!define MUI_FINISHPAGE_SHOWREADME_NOTCHECKED
!define MUI_FINISHPAGE_SHOWREADME_TEXT "Add a shortcut on the desktop"
!define MUI_FINISHPAGE_SHOWREADME_FUNCTION DesktopShortcut

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "license.txt"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Var Updating

Function .onInit
  ${GetParameters} $R0
  ClearErrors
  ${GetOptions} $R0 "/UPDATE" $R1
  ${IfNot} ${Errors}
    StrCpy $Updating "1"
    Sleep 1200 ; the game is closing
  ${Else}
    StrCpy $Updating "0"
  ${EndIf}
FunctionEnd

Function DesktopShortcut
  CreateShortCut "$DESKTOP\${APP}.lnk" "$INSTDIR\${EXENAME}" "" "$INSTDIR\${EXENAME}" 0
FunctionEnd

Section "Install"
  SetOutPath "$INSTDIR"
  ; the old program may still be shutting down: try again for a few seconds
  StrCpy $R2 0
  retry:
    ClearErrors
    Delete "$INSTDIR\${EXENAME}"
    IfFileExists "$INSTDIR\${EXENAME}" 0 gone
    IntOp $R2 $R2 + 1
    ${If} $R2 > 40
      ${If} ${Silent}
        Abort
      ${Else}
        MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "${APP} is still running. Close it, then click Retry." IDRETRY retry
        Abort
      ${EndIf}
    ${EndIf}
    Sleep 400
    Goto retry
  gone:
  File "/oname=${EXENAME}" "${EXE}"
  File "license.txt"
  File "/oname=font-licence.txt" "../assets/fonts/OFL.txt"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  WriteRegStr HKCU "Software\FlyingSimulatorNative" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\FlyingSimulatorNative" "Version" "${VERSION}"

  CreateDirectory "$SMPROGRAMS\${APP}"
  CreateShortCut "$SMPROGRAMS\${APP}\${APP}.lnk" "$INSTDIR\${EXENAME}" "" "$INSTDIR\${EXENAME}" 0
  CreateShortCut "$SMPROGRAMS\${APP}\Uninstall ${APP}.lnk" "$INSTDIR\Uninstall.exe"

  ; use the fastest graphics card (the Windows "High performance" setting for this program)
  WriteRegStr HKCU "Software\Microsoft\DirectX\UserGpuPreferences" "$INSTDIR\${EXENAME}" "GpuPreference=2;"

  WriteRegStr HKCU "${REG_UNINST}" "DisplayName" "${APP}"
  WriteRegStr HKCU "${REG_UNINST}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${REG_UNINST}" "Publisher" "${APP}"
  WriteRegStr HKCU "${REG_UNINST}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${REG_UNINST}" "DisplayIcon" "$INSTDIR\${EXENAME}"
  WriteRegStr HKCU "${REG_UNINST}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${REG_UNINST}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${REG_UNINST}" "NoModify" 1
  WriteRegDWORD HKCU "${REG_UNINST}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKCU "${REG_UNINST}" "EstimatedSize" "$0"
SectionEnd

; after a quiet update, start the game again
Function .onInstSuccess
  ${If} $Updating == "1"
    Exec '"$INSTDIR\${EXENAME}"'
  ${EndIf}
FunctionEnd

Section "Uninstall"
  Delete "$INSTDIR\${EXENAME}"
  Delete "$INSTDIR\license.txt"
  Delete "$INSTDIR\font-licence.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${APP}\${APP}.lnk"
  Delete "$SMPROGRAMS\${APP}\Uninstall ${APP}.lnk"
  RMDir "$SMPROGRAMS\${APP}"
  Delete "$DESKTOP\${APP}.lnk"
  DeleteRegValue HKCU "Software\Microsoft\DirectX\UserGpuPreferences" "$INSTDIR\${EXENAME}"
  DeleteRegKey HKCU "${REG_UNINST}"
  DeleteRegKey HKCU "Software\FlyingSimulatorNative"
  ${IfNot} ${Silent}
    MessageBox MB_YESNO "Also delete the downloaded map pictures and your settings?" IDNO keep
    RMDir /r "$LOCALAPPDATA\FlyingSimulator"
    keep:
  ${EndIf}
SectionEnd
