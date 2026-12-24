; Until 0.1.7 this program was called Danmate, which Windows takes for a different one.
; Removes it before installing. Settings and logins stay: both names share one data folder.

!define FORMER_NAME "Danmate"
!define FORMER_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${FORMER_NAME}"

Var FormerDirectory

!macro NSIS_HOOK_PREINSTALL
  ReadRegStr $FormerDirectory HKCU "${FORMER_KEY}" "UninstallString"
  ${If} $FormerDirectory != ""
    ; The registered path is quoted.
    StrCpy $FormerDirectory $FormerDirectory -1 1
    ${GetParent} $FormerDirectory $FormerDirectory
    !insertmacro CheckIfAppIsRunning "$FormerDirectory\danmate.exe" "${FORMER_NAME}"
    ; With this last argument the uninstaller runs in place, so that it can be waited for.
    ExecWait '"$FormerDirectory\uninstall.exe" /S _?=$FormerDirectory'
    Delete "$FormerDirectory\uninstall.exe"
    RMDir "$FormerDirectory"
  ${EndIf}
!macroend
