; AnyRec installer hooks (included by Tauri's NSIS template).
; Install and uninstall are both guarded so the app is never running while files are replaced or removed.

!macro NSIS_HOOK_PREINSTALL
  ; close a running copy so the executable can be replaced
  nsExec::Exec 'taskkill /F /IM anyrec.exe'
  Pop $0
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; nothing extra: shortcuts, registry entries and the uninstaller are created by the template.
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  nsExec::Exec 'taskkill /F /IM anyrec.exe'
  Pop $0
  ; remove "start with Windows" if the user had switched it on
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "AnyRec"
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ; the "Delete the application data" checkbox on the uninstall page also removes AnyRec's own data
  ; (settings, profiles, overlays, caches, plugins). Recordings in Videos\AnyRec are never touched.
  ${If} $DeleteAppDataCheckboxState = 1
    RMDir /r "$LOCALAPPDATA\AnyRec"
  ${EndIf}
!macroend
