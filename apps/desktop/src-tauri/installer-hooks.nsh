; Versions up to 0.1.4-alpha.10 had another executable name and app ID. The
; installer itself points the Start menu and desktop shortcuts at the new
; executable, but keeps the app ID in them, which Windows needs for
; notifications, and doesn't know about a taskbar pin.
!macro SIDEBAND_RENAMED_SHORTCUT shortcut
  !insertmacro IsShortcutTarget "${shortcut}" "$INSTDIR\$OldMainBinaryName"
  Pop $0
  ${If} $0 = 1
    !insertmacro SetShortcutTarget "${shortcut}" "$INSTDIR\${MAINBINARYNAME}.exe"
  ${EndIf}
  !insertmacro IsShortcutTarget "${shortcut}" "$INSTDIR\${MAINBINARYNAME}.exe"
  Pop $0
  ${If} $0 = 1
    !insertmacro SetLnkAppUserModelId "${shortcut}"
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ${If} $OldMainBinaryName == "socialspeak-desktop.exe"
    !insertmacro SIDEBAND_RENAMED_SHORTCUT "$SMPROGRAMS\${PRODUCTNAME}.lnk"
    !insertmacro SIDEBAND_RENAMED_SHORTCUT "$DESKTOP\${PRODUCTNAME}.lnk"
    !insertmacro SIDEBAND_RENAMED_SHORTCUT "$APPDATA\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar\${PRODUCTNAME}.lnk"
  ${EndIf}
!macroend
