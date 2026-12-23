; Extra steps for the Windows installer (electron-builder adds these to its own installer script).

!macro customHeader
  !define MUI_WELCOMEPAGE_TITLE "Welcome to Flying Simulator"
  !define MUI_WELCOMEPAGE_TEXT "Fly anywhere on the real Earth: real mountains, cities and airports.$\r$\n$\r$\nThis setup puts the game on your computer. The next steps let you choose where it goes.$\r$\n$\r$\nAfter that the game keeps itself up to date, like your web browser."
  !define MUI_FINISHPAGE_TITLE "Flying Simulator is ready"
  !define MUI_FINISHPAGE_TEXT "The game is installed. It will update itself in the background.$\r$\n$\r$\nClick Finish to close this window."
!macroend

!macro customInstall
  ; Windows: always use the strongest graphics card for this program (Settings > System > Display > Graphics)
  WriteRegStr HKCU "Software\Microsoft\DirectX\UserGpuPreferences" "$INSTDIR\${APP_EXECUTABLE_FILENAME}" "GpuPreference=2;"
!macroend

!macro customUnInstall
  DeleteRegValue HKCU "Software\Microsoft\DirectX\UserGpuPreferences" "$INSTDIR\${APP_EXECUTABLE_FILENAME}"
!macroend
