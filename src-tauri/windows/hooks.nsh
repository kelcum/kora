!macro NSIS_HOOK_POSTINSTALL
  StrCpy $R8 "$LOCALAPPDATA\Vitra"
  ${If} $R8 != $INSTDIR
  ${AndIf} ${FileExists} "$R8\vitra.exe"
    ${If} ${FileExists} "$SMPROGRAMS\Vitra.lnk"
      Delete "$SMPROGRAMS\Vitra.lnk"
      CreateShortcut "$SMPROGRAMS\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
      !insertmacro SetLnkAppUserModelId "$SMPROGRAMS\${PRODUCTNAME}.lnk"
    ${EndIf}
    ${If} ${FileExists} "$DESKTOP\Vitra.lnk"
      Delete "$DESKTOP\Vitra.lnk"
      CreateShortcut "$DESKTOP\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
      !insertmacro SetLnkAppUserModelId "$DESKTOP\${PRODUCTNAME}.lnk"
    ${EndIf}
    Delete /REBOOTOK "$R8\vitra.exe"
    Delete /REBOOTOK "$R8\uninstall.exe"
    RMDir /r /REBOOTOK "$R8\resources"
    RMDir /REBOOTOK "$R8"
    DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Vitra"
    DeleteRegKey HKCU "Software\vitra\Vitra"
    DeleteRegKey /ifempty HKCU "Software\vitra"
  ${EndIf}
  WriteRegStr SHCTX "${UNINSTKEY}" "DisplayName" "KØRA"
!macroend
