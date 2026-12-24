; "Start with Windows" must not outlive the program. Settings and history are kept.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Nitido"
  ${EndIf}
!macroend
