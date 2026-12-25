; Own only this installation's startup entry. Never remove another app's values.
!macro NSIS_HOOK_POSTUNINSTALL
  Push $R9
  ReadRegStr $R9 HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "BigDumbDog"
  ${If} $R9 == '"$INSTDIR\${MAINBINARYNAME}.exe"'
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "BigDumbDog"
  ${EndIf}
  Pop $R9
!macroend
