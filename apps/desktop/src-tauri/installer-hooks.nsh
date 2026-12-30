; Closes a running copy properly before its files are replaced or removed.
!macro CLOSE_TEAM_DAY
  IfFileExists "$INSTDIR\${MAINBINARYNAME}.exe" 0 +3
  ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --quit'
  Sleep 1500
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro CLOSE_TEAM_DAY
!macroend

; An update keeps the connection to Claude Code or OpenCode. Uninstalling removes it.
!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro CLOSE_TEAM_DAY
  ${If} $UpdateMode <> 1
    ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --disconnect'
  ${EndIf}
!macroend
