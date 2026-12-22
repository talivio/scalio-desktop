; Scalio installer (NSIS 3) for the Tauri app. Talivio desktop standard, STANDARD.md section 3.
;
; Takes the place of the .NET app (0.3.x), an Inno Setup install in Program Files: removes it after its own files are
; in place.
;
; Per user, no admin: %LOCALAPPDATA%\Programs\Talivio\Scalio, Start menu folder "Talivio", HKCU
; uninstall key com.talivio.scalio.
;   /S               silent install
;   /S /UPDATE       the app's updater: wait for the app, install over it, start it again
;   /SILENT, /VERYSILENT   old Inno flags (0.3.x updater): the same as /S /UPDATE
;   /NOLEGACY        leave an old Inno install alone (developer machines)
;   /D=<path>        other folder (last argument, unquoted)
;
; User data (%APPDATA%\Talivio\Scalio, %LOCALAPPDATA%\Talivio\Scalio and the old %LOCALAPPDATA%\Scalio) is never
; read, moved or deleted, not by the uninstaller either.
;
; Built by tools/desktop/build.ps1, which passes VERSION (SemVer), VERSION4 (a.b.c.0), PAYLOAD (folder with Scalio.exe,
; the licence texts and engine\), OUTDIR, KIT (talivio-desktop, for the images) and WEBVIEW2 (Microsoft's Evergreen
; bootstrapper).
;
; TEST_ID builds a variant for test-installer.ps1 in which every name is replaced, so that a test can
; never touch an installed Scalio.

Unicode true
ManifestDPIAware true

!macro Require NAME
  !ifndef ${NAME}
    !error "${NAME} is required"
  !endif
!macroend
!insertmacro Require VERSION
!insertmacro Require VERSION4
!insertmacro Require PAYLOAD
!insertmacro Require OUTDIR
!insertmacro Require KIT
!insertmacro Require WEBVIEW2

!ifdef TEST_ID
  !if "${TEST_ID}" == ""
    !error "TEST_ID is empty"
  !endif
  !define PRODUCT "TlvTest-${TEST_ID}"
  !define APP_ID "com.talivio.tlvtest-${TEST_ID}"
  !define INNO_ID "{TLVTEST-${TEST_ID}}_is1"
  !define APP_URL "https://example.invalid"
  ; Not compressed, so that the test can search the compiled file for names.
  SetCompress off
!else
  !define PRODUCT "Scalio"
  !define APP_ID "com.talivio.scalio"
  ; Inno Setup AppId of 0.3.x and older.
  !define INNO_ID "{28087688-645D-40AA-9214-C350CA80F6AE}_is1"
  !define APP_URL "https://scalio.talivio.com"
  SetCompressor /SOLID lzma
!endif

!define EXE "${PRODUCT}.exe"
!define UNINSTALL_ROOT "Software\Microsoft\Windows\CurrentVersion\Uninstall"
!define UNINSTALL_KEY "${UNINSTALL_ROOT}\${APP_ID}"
!define DIR_KEY "Software\Talivio\${PRODUCT}"

Name "${PRODUCT}"
OutFile "${OUTDIR}\${PRODUCT}_${VERSION}_x86_64-setup.exe"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\Talivio\${PRODUCT}"
InstallDirRegKey HKCU "${DIR_KEY}" "InstallDir"
BrandingText "Talivio"
ShowInstDetails nevershow
ShowUninstDetails nevershow

!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "FileFunc.nsh"

!define MUI_ICON "..\src-tauri\icons\icon.ico"
!define MUI_UNICON "..\src-tauri\icons\icon.ico"
!define MUI_HEADERIMAGE
!define MUI_HEADERIMAGE_BITMAP "${KIT}\design\installer\out\nsis-header.bmp"
!define MUI_HEADERIMAGE_UNBITMAP "${KIT}\design\installer\out\nsis-header.bmp"
!define MUI_WELCOMEFINISHPAGE_BITMAP "${KIT}\design\installer\out\nsis-sidebar.bmp"
!define MUI_ABORTWARNING

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\${EXE}"
; Desktop shortcut: a checkbox on the last page, off by default, never in a silent install.
!define MUI_FINISHPAGE_SHOWREADME ""
!define MUI_FINISHPAGE_SHOWREADME_NOTCHECKED
!define MUI_FINISHPAGE_SHOWREADME_TEXT "$(DesktopShortcut)"
!define MUI_FINISHPAGE_SHOWREADME_FUNCTION CreateDesktopShortcut
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

; The first one is the fallback; NSIS picks the user's Windows language.
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGEEX "lang" "Turkish"
!insertmacro MUI_LANGUAGE "Estonian"
!insertmacro MUI_LANGUAGE "German"
!insertmacro MUI_LANGUAGE "Arabic"
!insertmacro MUI_LANGUAGE "Spanish"
!insertmacro MUI_LANGUAGE "Finnish"
!insertmacro MUI_LANGUAGE "French"
!insertmacro MUI_LANGUAGE "Polish"

LangString DesktopShortcut ${LANG_ENGLISH} "Create a desktop shortcut"
LangString DesktopShortcut ${LANG_TURKISH} "Masaüstü kısayolu oluştur"
LangString DesktopShortcut ${LANG_ESTONIAN} "Loo töölauale otsetee"
LangString DesktopShortcut ${LANG_GERMAN} "Desktopverknüpfung erstellen"
LangString DesktopShortcut ${LANG_ARABIC} "إنشاء اختصار على سطح المكتب"
LangString DesktopShortcut ${LANG_SPANISH} "Crear un acceso directo en el escritorio"
LangString DesktopShortcut ${LANG_FINNISH} "Luo pikakuvake työpöydälle"
LangString DesktopShortcut ${LANG_FRENCH} "Créer un raccourci sur le Bureau"
LangString DesktopShortcut ${LANG_POLISH} "Utwórz skrót na pulpicie"

LangString AppRunning ${LANG_ENGLISH} "${PRODUCT} is running. It will be closed to continue."
LangString AppRunning ${LANG_TURKISH} "${PRODUCT} açık. Devam etmek için kapatılacak."
LangString AppRunning ${LANG_ESTONIAN} "${PRODUCT} töötab. Jätkamiseks see suletakse."
LangString AppRunning ${LANG_GERMAN} "${PRODUCT} läuft. Zum Fortfahren wird es geschlossen."
LangString AppRunning ${LANG_ARABIC} "${PRODUCT} قيد التشغيل. سيتم إغلاقه للمتابعة."
LangString AppRunning ${LANG_SPANISH} "${PRODUCT} está abierto. Se cerrará para continuar."
LangString AppRunning ${LANG_FINNISH} "${PRODUCT} on käynnissä. Se suljetaan, jotta voidaan jatkaa."
LangString AppRunning ${LANG_FRENCH} "${PRODUCT} est ouvert. Il sera fermé pour continuer."
LangString AppRunning ${LANG_POLISH} "${PRODUCT} jest uruchomiony. Zostanie zamknięty, aby kontynuować."

!define WEBVIEW2_URL "https://go.microsoft.com/fwlink/p/?LinkId=2124703"
LangString NoWebView ${LANG_ENGLISH} "${PRODUCT} is installed, but it needs the Microsoft Edge WebView2 Runtime to show its window, and that could not be installed. You can get it here: ${WEBVIEW2_URL}"
LangString NoWebView ${LANG_TURKISH} "${PRODUCT} kuruldu, ama penceresini gösterebilmesi için gereken Microsoft Edge WebView2 Runtime kurulamadı. Buradan indirebilirsin: ${WEBVIEW2_URL}"
LangString NoWebView ${LANG_ESTONIAN} "${PRODUCT} on paigaldatud, kuid selle akna kuvamiseks vajalikku Microsoft Edge WebView2 Runtime'i ei õnnestunud paigaldada. Selle saab siit: ${WEBVIEW2_URL}"
LangString NoWebView ${LANG_GERMAN} "${PRODUCT} ist installiert, aber die für das Fenster benötigte Microsoft Edge WebView2 Runtime konnte nicht installiert werden. Hier ist sie erhältlich: ${WEBVIEW2_URL}"
LangString NoWebView ${LANG_ARABIC} "تم تثبيت ${PRODUCT}، لكن تعذر تثبيت Microsoft Edge WebView2 Runtime اللازم لعرض نافذته. يمكن تنزيله من هنا: ${WEBVIEW2_URL}"
LangString NoWebView ${LANG_SPANISH} "${PRODUCT} está instalado, pero no se pudo instalar Microsoft Edge WebView2 Runtime, necesario para mostrar su ventana. Se puede descargar aquí: ${WEBVIEW2_URL}"
LangString NoWebView ${LANG_FINNISH} "${PRODUCT} on asennettu, mutta sen ikkunan näyttämiseen tarvittavaa Microsoft Edge WebView2 Runtimea ei voitu asentaa. Sen voi ladata täältä: ${WEBVIEW2_URL}"
LangString NoWebView ${LANG_FRENCH} "${PRODUCT} est installé, mais Microsoft Edge WebView2 Runtime, nécessaire pour afficher sa fenêtre, n'a pas pu être installé. Il est disponible ici : ${WEBVIEW2_URL}"
LangString NoWebView ${LANG_POLISH} "Program ${PRODUCT} jest zainstalowany, ale nie udało się zainstalować Microsoft Edge WebView2 Runtime, potrzebnego do wyświetlenia okna. Można go pobrać tutaj: ${WEBVIEW2_URL}"

VIProductVersion "${VERSION4}"
VIFileVersion "${VERSION4}"
VIAddVersionKey /LANG=0 "ProductName" "${PRODUCT}"
VIAddVersionKey /LANG=0 "CompanyName" "Talivio"
VIAddVersionKey /LANG=0 "FileDescription" "${PRODUCT} Setup"
VIAddVersionKey /LANG=0 "LegalCopyright" "© 2026 Talivio Technology OÜ"
VIAddVersionKey /LANG=0 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=0 "ProductVersion" "${VERSION}"

; Every file of the payload except the exe: build.ps1 fails when the payload holds another one.
!macro EachFile ACTION
  !insertmacro ${ACTION} "THIRD-PARTY-LICENSES.txt"
  !insertmacro ${ACTION} "engine\realesrgan-ncnn-vulkan.exe"
  !insertmacro ${ACTION} "engine\vcomp140.dll"
  !insertmacro ${ACTION} "engine\LICENSE-Real-ESRGAN-ncnn-vulkan.txt"
  !insertmacro ${ACTION} "engine\LICENSE-Real-ESRGAN.txt"
  !insertmacro ${ACTION} "engine\LICENSE-ncnn.txt"
  !insertmacro ${ACTION} "engine\THIRD-PARTY-NOTICES.txt"
  !insertmacro ${ACTION} "engine\models\realesrgan-x4plus.bin"
  !insertmacro ${ACTION} "engine\models\realesrgan-x4plus.param"
  !insertmacro ${ACTION} "engine\models\realesrgan-x4plus-anime.bin"
  !insertmacro ${ACTION} "engine\models\realesrgan-x4plus-anime.param"
!macroend
!macro InstallFile NAME
  File "/oname=${NAME}" "${PAYLOAD}\${NAME}"
!macroend
!macro DeleteFile NAME
  Delete "$INSTDIR\${NAME}"
!macroend

Var Update    ; 1 = started by an updater: wait for the app, start it again afterwards
Var NoLegacy  ; 1 = /NOLEGACY
Var Running   ; result of IsRunning and WaitForExit
Var WebView   ; result of FindWebView2

; ── Closing the app ─────────────────────────────────────────────────────────
; Asked to close, the app stops its engine and leaves by itself. The kill is the last step, after 30 s; it takes the
; engine with it (/T), whose files would be locked otherwise.

!macro ClosingFunctions UN
Function ${UN}IsRunning
  Push $0
  nsExec::Exec '"$SYSDIR\cmd.exe" /c ""$SYSDIR\tasklist.exe" /NH /FI "IMAGENAME eq ${EXE}" | "$SYSDIR\find.exe" /I "${EXE}""'
  Pop $0
  StrCpy $Running 0
  ${If} $0 == 0
    StrCpy $Running 1
  ${EndIf}
  Pop $0
FunctionEnd

; Up to 30 s. $Running = 1 when the app is still there.
Function ${UN}WaitForExit
  Push $1
  ${For} $1 1 30
    Call ${UN}IsRunning
    ${If} $Running == 0
      ${Break}
    ${EndIf}
    Sleep 1000
  ${Next}
  Pop $1
FunctionEnd

Function ${UN}WaitThenKill
  Push $0
  Call ${UN}WaitForExit
  ${If} $Running == 1
    nsExec::Exec '"$SYSDIR\taskkill.exe" /F /T /IM "${EXE}"'
    Pop $0
    Sleep 1000
  ${EndIf}
  Pop $0
FunctionEnd

; Asks (not in a silent run), sends a normal close, waits, kills only then.
Function ${UN}AskAndClose
  Push $0
  Call ${UN}IsRunning
  ${If} $Running == 1
    ${IfNot} ${Silent}
      MessageBox MB_OKCANCEL|MB_ICONINFORMATION "$(AppRunning)" IDOK +2
      Abort
    ${EndIf}
    nsExec::Exec '"$SYSDIR\taskkill.exe" /IM "${EXE}"'
    Pop $0
    Call ${UN}WaitThenKill
  ${EndIf}
  Pop $0
FunctionEnd
!macroend
!insertmacro ClosingFunctions ""
!insertmacro ClosingFunctions "un."

; ── Install ─────────────────────────────────────────────────────────────────

!macro HasSwitch SWITCH RESULT
  ${GetParameters} $R0
  ClearErrors
  ${GetOptions} $R0 "${SWITCH}" $R1
  ${If} ${Errors}
    StrCpy ${RESULT} 0
  ${Else}
    StrCpy ${RESULT} 1
  ${EndIf}
!macroend

Function .onInit
  !insertmacro HasSwitch "/UPDATE" $Update
  !insertmacro HasSwitch "/NOLEGACY" $NoLegacy
  !insertmacro HasSwitch "/VERYSILENT" $0
  !insertmacro HasSwitch "/SILENT" $1
  ${If} $0 == 1
  ${OrIf} $1 == 1
    StrCpy $Update 1
  ${EndIf}
  ${If} $Update == 1
    SetSilent silent
  ${EndIf}
FunctionEnd

Function CreateDesktopShortcut
  CreateShortcut "$DESKTOP\${PRODUCT}.lnk" "$INSTDIR\${EXE}"
FunctionEnd

; Removes the Inno Setup install registered under ROOT (registry view set by the caller). Per machine
; it needs admin: "runas" shows UAC. Refused or failed: the old copy stays, and the next update asks again.
!macro RemoveInno ROOT VERB
  ReadRegStr $2 ${ROOT} "${UNINSTALL_ROOT}\${INNO_ID}" "UninstallString"
  ; Quoted: "...\unins000.exe"
  StrCpy $3 $2 1
  ${If} $3 == '"'
    StrCpy $2 $2 "" 1
    StrCpy $2 $2 -1
  ${EndIf}
  ${If} $2 != ""
  ${AndIf} ${FileExists} "$2"
    ClearErrors
    ExecShellWait "${VERB}" "$2" "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART"
    ${IfNot} ${Errors}
      ; The uninstaller goes on from a copy in %TEMP%; it is done when its own file is gone (60 s at
      ; most).
      ${For} $3 1 120
        ${IfNot} ${FileExists} "$2"
          ${Break}
        ${EndIf}
        Sleep 500
      ${Next}
    ${EndIf}
    ClearErrors
  ${EndIf}
!macroend

Function RemoveInnoInstalls
  !insertmacro RemoveInno HKCU "open"
  SetRegView 64
  !insertmacro RemoveInno HKLM "runas"
  SetRegView 32
  !insertmacro RemoveInno HKLM "runas"
  SetRegView default
FunctionEnd

; WebView2 Runtime: part of Windows 11, missing on some Windows 10 machines. $WebView = 1 when found.
!macro CheckWebView2 ROOT KEY
  ${If} $WebView == 0
    ReadRegStr $0 ${ROOT} "${KEY}\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
    ${If} $0 != ""
    ${AndIf} $0 != "0.0.0.0"
      StrCpy $WebView 1
    ${EndIf}
  ${EndIf}
!macroend

Function FindWebView2
  StrCpy $WebView 0
  !insertmacro CheckWebView2 HKLM "SOFTWARE\WOW6432Node"
  !insertmacro CheckWebView2 HKLM "SOFTWARE"
  !insertmacro CheckWebView2 HKCU "Software"
FunctionEnd

; Per-user install with Microsoft's bootstrapper. It needs the network; the install succeeds without.
Function EnsureWebView2
  Call FindWebView2
  ${If} $WebView == 0
    InitPluginsDir
    File "/oname=$PLUGINSDIR\MicrosoftEdgeWebview2Setup.exe" "${WEBVIEW2}"
    ExecWait '"$PLUGINSDIR\MicrosoftEdgeWebview2Setup.exe" /silent /install'
    Call FindWebView2
    ${If} $WebView == 0
      MessageBox MB_OK|MB_ICONEXCLAMATION "$(NoWebView)" /SD IDOK
    ${EndIf}
    ClearErrors
  ${EndIf}
FunctionEnd

Section "Install"
  SetShellVarContext current

  ${If} $Update == 1
    ; The updater's app is already leaving.
    Call WaitThenKill
  ${Else}
    Call AskAndClose
  ${EndIf}

  ClearErrors
  CreateDirectory "$INSTDIR\engine\models"
  SetOutPath "$INSTDIR"
  !insertmacro EachFile InstallFile
  ; Last: until here the old exe is whole.
  StrCpy $0 1 ; asking for the error flag also clears it
  ${IfNot} ${Errors}
    File "${PAYLOAD}\${EXE}"
    ${IfNot} ${Errors}
      StrCpy $0 0
    ${EndIf}
  ${EndIf}
  ${If} $0 == 1
    ; A file is locked by another program: the old version goes on.
    ${If} $Update == 1
    ${AndIf} ${FileExists} "$INSTDIR\${EXE}"
      Exec '"$INSTDIR\${EXE}"'
    ${EndIf}
    SetErrorLevel 2
    Abort
  ${EndIf}

  WriteRegStr HKCU "${DIR_KEY}" "InstallDir" "$INSTDIR"

  CreateDirectory "$SMPROGRAMS\Talivio"
  CreateShortcut "$SMPROGRAMS\Talivio\${PRODUCT}.lnk" "$INSTDIR\${EXE}"

  WriteUninstaller "$INSTDIR\Uninstall.exe"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${PRODUCT}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "Talivio"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\${EXE}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "URLInfoAbout" "${APP_URL}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
  ; Only what is ours: the folder can hold other files (/D=).
  ${GetSize} "$INSTDIR" "/M=${EXE} /S=0K /G=0" $0 $1 $2
  ${GetSize} "$INSTDIR\engine" "/S=0K" $3 $1 $2
  IntOp $0 $0 + $3
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "EstimatedSize" "$0"

  ; Only now that the new version is complete: a refused UAC question or a full disk never leaves the user with none.
  ${If} $NoLegacy == 0
    Call RemoveInnoInstalls
  ${EndIf}

  Call EnsureWebView2

  ; Per-user installer: this starts the app as the current user, not elevated.
  ${If} $Update == 1
    Exec '"$INSTDIR\${EXE}" --updated'
  ${EndIf}
SectionEnd

; ── Uninstall ───────────────────────────────────────────────────────────────

Section "Uninstall"
  SetShellVarContext current

  Call un.AskAndClose
  Sleep 500

  ; Only what this installer put there, folders only when empty.
  SetOutPath "$TEMP"
  Delete "$INSTDIR\${EXE}"
  !insertmacro EachFile DeleteFile
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR\engine\models"
  RMDir "$INSTDIR\engine"
  RMDir "$INSTDIR"
  RMDir "$LOCALAPPDATA\Programs\Talivio"

  Delete "$SMPROGRAMS\Talivio\${PRODUCT}.lnk"
  RMDir "$SMPROGRAMS\Talivio"
  Delete "$DESKTOP\${PRODUCT}.lnk"

  DeleteRegKey HKCU "${UNINSTALL_KEY}"
  DeleteRegKey HKCU "${DIR_KEY}"
  DeleteRegKey /ifempty HKCU "Software\Talivio"
SectionEnd
