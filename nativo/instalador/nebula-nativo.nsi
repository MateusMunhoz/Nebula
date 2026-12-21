; O instalador do app nativo (fase K). O nativo/publicar.cjs gera com o makensis, passando:
;   /DVERSAO=X.Y.Z /DEXE=<nebula-iced.exe> /DBIN=<pasta bin do projeto> /DICONE=<icone.ico> /DSAIDA=<instalador.exe>
; Instala só para a pessoa (sem administrador) em %LOCALAPPDATA%\Programs\Nebula Nativo, com atalhos no Menu Iniciar e na área
; de trabalho, à parte do app atual. Não registra o telap2p://: os convites continuam abrindo o app atual.
; Em silêncio (/S, como na atualização pelo app), espera o app fechar, troca os arquivos e, com /abrir, abre a versão nova.

Unicode true
SetCompressor /SOLID lzma
RequestExecutionLevel user

!include "MUI2.nsh"
!include "FileFunc.nsh"
!include "LogicLib.nsh"

!define NOME "Nebula Nativo"
!define APP_EXE "Nebula Nativo.exe"
; O app procura este arquivo ao lado dele para saber que foi instalado (atualizacao.rs)
!define DESINSTALADOR "Desinstalar Nebula Nativo.exe"
!define CHAVE "Software\Microsoft\Windows\CurrentVersion\Uninstall\NebulaNativo"

Name "${NOME}"
OutFile "${SAIDA}"
InstallDir "$LOCALAPPDATA\Programs\${NOME}"
; Na atualização, a mesma pasta de antes
InstallDirRegKey HKCU "${CHAVE}" "InstallLocation"
BrandingText "Nebula nativo ${VERSAO} (beta)"

!define MUI_ICON "${ICONE}"
!define MUI_UNICON "${ICONE}"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP_EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "Abrir o Nebula nativo"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "PortugueseBR"

VIProductVersion "${VERSAO}.0"
VIAddVersionKey /LANG=${LANG_PORTUGUESEBR} "ProductName" "${NOME}"
VIAddVersionKey /LANG=${LANG_PORTUGUESEBR} "FileDescription" "Instalador do Nebula nativo"
VIAddVersionKey /LANG=${LANG_PORTUGUESEBR} "FileVersion" "${VERSAO}"
VIAddVersionKey /LANG=${LANG_PORTUGUESEBR} "ProductVersion" "${VERSAO}"
VIAddVersionKey /LANG=${LANG_PORTUGUESEBR} "LegalCopyright" "Nebula"

; O .exe aberto não deixa ser trocado: espera o app fechar (até ~20 s; depois pergunta, ou desiste em silêncio)
!macro EsperarOApp UN
Function ${UN}EsperarOApp
  StrCpy $1 0
  laco:
    IfFileExists "$INSTDIR\${APP_EXE}" 0 livre
    ClearErrors
    FileOpen $0 "$INSTDIR\${APP_EXE}" a
    IfErrors ocupado
    FileClose $0
    Goto livre
  ocupado:
    IntOp $1 $1 + 1
    IntCmp $1 40 0 espera 0
    IfSilent 0 +2
      Abort
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "O Nebula nativo está aberto. Feche o app e clique em Repetir." IDRETRY +2
    Abort
    StrCpy $1 0
  espera:
    Sleep 500
    Goto laco
  livre:
FunctionEnd
!macroend
!insertmacro EsperarOApp ""
!insertmacro EsperarOApp "un."

Section "Nebula Nativo"
  Call EsperarOApp
  SetOutPath "$INSTDIR"
  File "/oname=${APP_EXE}" "${EXE}"
  SetOutPath "$INSTDIR\bin"
  File "${BIN}\audiocap.exe"
  File "${BIN}\midia.exe"
  File "${BIN}\videocap.exe"
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\${DESINSTALADOR}"

  CreateShortcut "$SMPROGRAMS\${NOME}.lnk" "$INSTDIR\${APP_EXE}"
  ; Na atualização em silêncio, o atalho da área de trabalho que a pessoa apagou não volta
  ${IfNot} ${Silent}
    CreateShortcut "$DESKTOP\${NOME}.lnk" "$INSTDIR\${APP_EXE}"
  ${EndIf}

  WriteRegStr HKCU "${CHAVE}" "DisplayName" "${NOME} (beta)"
  WriteRegStr HKCU "${CHAVE}" "DisplayVersion" "${VERSAO}"
  WriteRegStr HKCU "${CHAVE}" "Publisher" "Nebula"
  WriteRegStr HKCU "${CHAVE}" "DisplayIcon" "$INSTDIR\${APP_EXE}"
  WriteRegStr HKCU "${CHAVE}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${CHAVE}" "UninstallString" '"$INSTDIR\${DESINSTALADOR}"'
  WriteRegStr HKCU "${CHAVE}" "QuietUninstallString" '"$INSTDIR\${DESINSTALADOR}" /S'
  WriteRegDWORD HKCU "${CHAVE}" "NoModify" 1
  WriteRegDWORD HKCU "${CHAVE}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${CHAVE}" "EstimatedSize" $0

  ; O Explorer guarda os ícones: sem este aviso, os atalhos podem ficar com o da versão anterior (SHCNE_ASSOCCHANGED)
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'

  ; A atualização pelo app pede para abrir a versão nova no fim
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/abrir" $1
  ${IfNot} ${Errors}
    Exec '"$INSTDIR\${APP_EXE}"'
  ${EndIf}
SectionEnd

Section "Uninstall"
  Call un.EsperarOApp
  Delete "$INSTDIR\${APP_EXE}"
  Delete "$INSTDIR\bin\audiocap.exe"
  Delete "$INSTDIR\bin\midia.exe"
  Delete "$INSTDIR\bin\videocap.exe"
  RMDir "$INSTDIR\bin"
  Delete "$INSTDIR\${DESINSTALADOR}"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${NOME}.lnk"
  Delete "$DESKTOP\${NOME}.lnk"
  DeleteRegKey HKCU "${CHAVE}"
  ; Os dados (%LOCALAPPDATA%\Nebula-nativo: conta, preferências, downloads) ficam, como no app atual
SectionEnd
