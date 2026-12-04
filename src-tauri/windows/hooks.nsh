; Удаление CryVPN: убрать то, что программа поставила по выбору человека.
; При обновлении из приложения (/UPDATE) не трогаем — программа остаётся.
;
; 1. Задание автозапуска (галка «Запускать вместе с Windows»), иначе
;    Windows при входе искала бы удалённую программу.
; 2. Своя служба защиты ИИ (галка «Claude и ChatGPT только через VPN»),
;    если она наша — лежит в Program Files\CryVPN Guard. Служба отдельной
;    программы CryVPN Guard AI — не наша, её не трогаем. Удаление службы
;    и её правил требует прав администратора: Windows спросит разрешения.
${UnStrLoc}

!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    nsExec::Exec 'schtasks /delete /tn CryVPNAutostart /f'
    Pop $0
    ReadRegStr $1 HKLM "SYSTEM\CurrentControlSet\Services\CryGUARD" "ImagePath"
    ${UnStrLoc} $2 $1 "\CryVPN Guard\cryguard-ctl.exe" ">"
    ${If} $2 != ""
      ExecShellWait "runas" "$SYSDIR\cmd.exe" '/c ""$PROGRAMFILES64\CryVPN Guard\cryguard-ctl.exe" uninstall & rmdir /s /q "$PROGRAMFILES64\CryVPN Guard""' SW_HIDE
    ${EndIf}
  ${EndIf}
!macroend
