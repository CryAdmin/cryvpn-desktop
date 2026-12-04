; Удаление CryVPN: убрать задание автозапуска (галка «Запускать вместе
; с Windows»), иначе Windows при входе искала бы удалённую программу.
; При обновлении из приложения (/UPDATE) не трогаем — программа остаётся.
!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    nsExec::Exec 'schtasks /delete /tn CryVPNAutostart /f'
    Pop $0
  ${EndIf}
!macroend
