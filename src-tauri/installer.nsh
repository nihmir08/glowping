; Glowping takes back what it has written down about itself, but not if a newer version is about to follow.
!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    nsExec::Exec '"$INSTDIR\glowping.exe" --uninstall'
    Pop $0
  ${EndIf}
!macroend

; The place where it was installed is not needed any more either.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    DeleteRegKey HKCU "Software\Glowping\Glowping"
    DeleteRegKey /ifempty HKCU "Software\Glowping"
  ${EndIf}
!macroend
