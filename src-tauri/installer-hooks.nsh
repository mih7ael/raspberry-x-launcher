; The app used to be called "LAMA LAUNCHER". Windows sees the new name as a
; different program, so remove the old one before installing this one.
; Silent mode never deletes the library: that needs /DELETEAPPDATA.
!macro NSIS_HOOK_PREINSTALL
  ReadRegStr $R0 HKCU "Software\LAMA\LAMA LAUNCHER" ""
  ReadRegStr $R1 HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\LAMA LAUNCHER" "UninstallString"
  ${If} $R0 != ""
  ${AndIf} $R1 != ""
  ${AndIf} $R0 != $INSTDIR
  ${AndIf} ${FileExists} "$R0\uninstall.exe"
    DetailPrint "Removing the old LAMA LAUNCHER"
    ; _?= makes it run in place, so ExecWait really waits. It can't delete
    ; itself then; that is done here.
    ClearErrors
    ExecWait '"$R0\uninstall.exe" /S _?=$R0' $R2
    ${IfNot} ${Errors}
    ${AndIf} $R2 = 0
      Delete "$R0\uninstall.exe"
      RMDir "$R0"
      DeleteRegKey HKCU "Software\LAMA\LAMA LAUNCHER"
      DeleteRegKey /ifempty HKCU "Software\LAMA"
    ${EndIf}
  ${EndIf}
  ClearErrors
!macroend

; Make Windows load the new app icon instead of showing a remembered one
; (SHCNE_ASSOCCHANGED).
!macro NSIS_HOOK_POSTINSTALL
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0x1000, p 0, p 0)'
!macroend
