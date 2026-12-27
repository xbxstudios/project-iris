; Removes what Iris set up with admin rights: the webcam, its task and the firewall rule. Windows asks once.
; An update keeps all of it, and a silent uninstall can't ask.
!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
  ${AndIfNot} ${Silent}
    ${If} ${FileExists} "$PROGRAMFILES64\${PRODUCTNAME}\iris_camera.dll"
      ExecShellWait "runas" "$INSTDIR\${MAINBINARYNAME}.exe" "--uninstall" SW_HIDE
    ${EndIf}
  ${EndIf}
!macroend
