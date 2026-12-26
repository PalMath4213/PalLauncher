Unicode true
!include MUI2.nsh
!include LogicLib.nsh
Name "PalLauncher"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\PalLauncher"
RequestExecutionLevel user
SetCompressor /SOLID lzma
!define MUI_ICON "${ICON}"
!define MUI_UNICON "${ICON}"
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\PalLauncher"
!define MUI_FINISHPAGE_RUN "$INSTDIR\pallauncher.exe"
!define MUI_FINISHPAGE_RUN_TEXT "$(TextRun)"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
; la prima è quella usata quando Windows non è in nessuna delle due
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Italian"
LangString TextRun ${LANG_ENGLISH} "Open PalLauncher"
LangString TextRun ${LANG_ITALIAN} "Apri PalLauncher"
LangString TextOpen ${LANG_ENGLISH} "PalLauncher is open. Close it and continue?"
LangString TextOpen ${LANG_ITALIAN} "PalLauncher è aperto. Lo chiudo e continuo?"
LangString TextStuck ${LANG_ENGLISH} "PalLauncher is still open and nothing was changed. Restart your PC and try again."
LangString TextStuck ${LANG_ITALIAN} "PalLauncher è ancora aperto e non è stato cambiato niente. Riavvia il PC e riprova."

; Windows non lascia scrivere su un programma in esecuzione. $0 = 1 se è aperto.
!macro IsOpen
  StrCpy $0 0
  ${If} ${FileExists} "$INSTDIR\pallauncher.exe"
    ClearErrors
    FileOpen $1 "$INSTDIR\pallauncher.exe" a
    ${If} ${Errors}
      StrCpy $0 1
    ${Else}
      FileClose $1
    ${EndIf}
  ${EndIf}
!macroend

!macro CloseIt
  !insertmacro IsOpen
  ${If} $0 = 1
    MessageBox MB_OKCANCEL|MB_ICONQUESTION "$(TextOpen)" /SD IDOK IDOK +2
    Abort
    nsExec::Exec `taskkill /F /IM pallauncher.exe`
    Pop $1
    ${For} $2 1 20
      Sleep 250
      !insertmacro IsOpen
      ${If} $0 = 0
        ${ExitFor}
      ${EndIf}
    ${Next}
    ${If} $0 = 1
      MessageBox MB_ICONSTOP "$(TextStuck)" /SD IDOK
      Abort
    ${EndIf}
  ${EndIf}
!macroend

Section
  !insertmacro CloseIt
  SetOutPath "$INSTDIR"
  File /r "${SRC}/*.*"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\PalLauncher.lnk" "$INSTDIR\pallauncher.exe"
  CreateShortcut "$DESKTOP\PalLauncher.lnk" "$INSTDIR\pallauncher.exe"
  WriteRegStr HKCU "${KEY}" "DisplayName" "PalLauncher"
  WriteRegStr HKCU "${KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\pallauncher.exe"
  WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "${KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${KEY}" "NoRepair" 1
SectionEnd

; Le app installate dal launcher e le sue impostazioni restano.
Section Uninstall
  !insertmacro CloseIt
  Delete "$INSTDIR\pallauncher.exe"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\LIBRERIE.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  RMDir /r "$LOCALAPPDATA\pallauncher\aggiornamenti"
  Delete "$SMPROGRAMS\PalLauncher.lnk"
  Delete "$DESKTOP\PalLauncher.lnk"
  DeleteRegKey HKCU "${KEY}"
SectionEnd
