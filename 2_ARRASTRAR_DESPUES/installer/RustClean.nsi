; Instalador de RustClean. Se instala solo para el usuario actual, sin pedir
; permisos de administrador. Uso: makensis -DEXE=ruta -DVER=0.6.0 -DOUT=salida.exe RustClean.nsi
Unicode true
ManifestDPIAware true
ManifestSupportedOS all
RequestExecutionLevel user
SetCompressor /SOLID lzma
!include MUI2.nsh
!include LogicLib.nsh
!include x64.nsh
!include WinVer.nsh
SetFont "Segoe UI" 9

Name "RustClean"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\RustClean"
InstallDirRegKey HKCU "Software\RustClean" "Carpeta"
BrandingText " "
!define CLAVE "Software\Microsoft\Windows\CurrentVersion\Uninstall\RustClean"
!define DATOS "$LOCALAPPDATA\RustClean"
VIProductVersion "${VER}.0"
VIAddVersionKey /LANG=0 "ProductName" "RustClean"
VIAddVersionKey /LANG=0 "FileDescription" "RustClean Setup"
VIAddVersionKey /LANG=0 "FileVersion" "${VER}"
VIAddVersionKey /LANG=0 "ProductVersion" "${VER}"
VIAddVersionKey /LANG=0 "LegalCopyright" "Copyright 2026 RUST_SOLUTIONS"
VIAddVersionKey /LANG=0 "CompanyName" "RUST_SOLUTIONS"

!define MUI_ICON "..\RustClean.ico"
!define MUI_UNICON "..\RustClean.ico"
!define FONDO 0B0E12
!define TINTA F4F7FC
!define SUAVE B9C9D8
!define MUI_BGCOLOR ${FONDO}
!define MUI_TEXTCOLOR ${TINTA}
!define MUI_INSTFILESPAGE_COLORS "${SUAVE} 12171D"
!define MUI_INSTFILESPAGE_PROGRESSBAR "smooth"
!define MUI_WELCOMEFINISHPAGE_BITMAP "lado191.bmp"
!define MUI_UNWELCOMEFINISHPAGE_BITMAP "lado191.bmp"
!define MUI_CUSTOMFUNCTION_GUIINIT Marco
!define MUI_CUSTOMFUNCTION_UNGUIINIT un.Marco

Var Casilla
Var Escritorio
Var Imagen

!define MUI_WELCOMEPAGE_TITLE "$(BIEN_T)"
!define MUI_WELCOMEPAGE_TEXT "$(BIEN_X)"
!define MUI_PAGE_CUSTOMFUNCTION_SHOW Bienvenida
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE BienvenidaSalir
!insertmacro MUI_PAGE_WELCOME
!define MUI_PAGE_CUSTOMFUNCTION_SHOW Progreso
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_TITLE "$(FIN_T)"
!define MUI_FINISHPAGE_TEXT "$(FIN_X)"
!define MUI_FINISHPAGE_BUTTON "$(CERRAR)"
!define MUI_FINISHPAGE_RUN "$INSTDIR\RustClean.exe"
!define MUI_FINISHPAGE_RUN_TEXT "$(ABRIR)"
!define MUI_FINISHPAGE_NOREBOOTSUPPORT
!define MUI_PAGE_CUSTOMFUNCTION_SHOW Final
!insertmacro MUI_PAGE_FINISH

!define MUI_WELCOMEPAGE_TITLE "$(UN_T)"
!define MUI_WELCOMEPAGE_TEXT "$(UN_X)"
!define MUI_PAGE_CUSTOMFUNCTION_SHOW un.Bienvenida
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE un.BienvenidaSalir
!insertmacro MUI_UNPAGE_WELCOME
!define MUI_PAGE_CUSTOMFUNCTION_SHOW un.Progreso
!insertmacro MUI_UNPAGE_INSTFILES
!define MUI_FINISHPAGE_TITLE "$(UNFIN_T)"
!define MUI_FINISHPAGE_TEXT "$(UNFIN_X)"
!define MUI_FINISHPAGE_BUTTON "$(CERRAR)"
!define MUI_PAGE_CUSTOMFUNCTION_SHOW un.Final
!insertmacro MUI_UNPAGE_FINISH

!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "SpanishInternational"
!insertmacro MUI_LANGUAGE "Spanish"
!macro T id es en
 LangString ${id} ${LANG_ENGLISH} `${en}`
 LangString ${id} ${LANG_SPANISH} `${es}`
 LangString ${id} ${LANG_SPANISHINTERNATIONAL} `${es}`
!macroend
!insertmacro T BIEN_T "Instalar RustClean ${VER}" "Install RustClean ${VER}"
!insertmacro T BIEN_X "Limpieza y mantenimiento para Windows.$\r$\n$\r$\nSe instala solo para tu usuario, sin permisos de administrador. Si ya lo tienes, se actualiza y conserva tus ajustes y la cuarentena." "Cleaning and maintenance for Windows.$\r$\n$\r$\nIt installs for your user only, with no administrator permission. If you already have it, it is updated and your settings and quarantine are kept."
!insertmacro T INSTALAR "Instalar" "Install"
!insertmacro T ICONO "Crear acceso directo en el escritorio" "Create a desktop shortcut"
!insertmacro T PROG_T "Instalando" "Installing"
!insertmacro T PROG_X "Tarda unos segundos." "This takes a few seconds."
!insertmacro T FIN_T "RustClean está listo" "RustClean is ready"
!insertmacro T FIN_X "Lo encontrarás en el menú Inicio. Para quitarlo, usa Aplicaciones en la Configuración de Windows." "You'll find it in the Start menu. To remove it, use Apps in Windows Settings."
!insertmacro T ABRIR "Abrir RustClean ahora" "Open RustClean now"
!insertmacro T CERRAR "Terminar" "Finish"
!insertmacro T UN_T "Desinstalar RustClean" "Uninstall RustClean"
!insertmacro T UN_X "Se quitarán el programa y sus accesos directos.$\r$\n$\r$\nLa cuarentena puede guardar archivos tuyos. Si no marcas la casilla, se queda en el equipo y la recuperas al volver a instalar." "The program and its shortcuts will be removed.$\r$\n$\r$\nQuarantine may hold files of yours. Unless you tick the box, it stays on this PC and comes back if you install again."
!insertmacro T QUITAR "Desinstalar" "Uninstall"
!insertmacro T BORRAR "Borrar también la cuarentena, los ajustes y el historial. No se puede deshacer." "Also erase quarantine, settings and history. This can't be undone."
!insertmacro T UNPROG_T "Desinstalando" "Uninstalling"
!insertmacro T UNFIN_T "RustClean se ha desinstalado" "RustClean has been uninstalled"
!insertmacro T UNFIN_X "El programa ya no está en este equipo." "The program is no longer on this PC."
!insertmacro T UNFIN_Q "El programa ya no está en este equipo. Tus ajustes y la cuarentena se han conservado." "The program is no longer on this PC. Your settings and quarantine have been kept."
!insertmacro T ABIERTO "RustClean está abierto. Ciérralo y pulsa Reintentar." "RustClean is open. Close it and press Retry."
!insertmacro T VIEJO "RustClean necesita Windows 10 o posterior de 64 bits." "RustClean needs 64-bit Windows 10 or later."

!macro COMUN un
; La app reserva este nombre mientras está abierta.
Function ${un}Abierta
 ${Do}
  System::Call 'kernel32::OpenMutexW(i 0x100000, i 0, w "RustClean_en_uso") p .r0 ?e'
  Pop $1
  ${If} $0 P<> 0
   System::Call 'kernel32::CloseHandle(p r0)'
  ${ElseIf} $1 <> 5
   Return
  ${EndIf}
  MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(ABIERTO)" /SD IDCANCEL IDRETRY +3
  SetErrorLevel 2
  Abort
 ${Loop}
FunctionEnd
; Marco oscuro, igual que la app.
Function ${un}Marco
 System::Call 'dwmapi::DwmSetWindowAttribute(p $HWNDPARENT, i 20, *i 1, i 4)'
 System::Call 'dwmapi::DwmSetWindowAttribute(p $HWNDPARENT, i 35, *i 0x120E0B, i 4)'
 SetCtlColors $HWNDPARENT ${TINTA} ${FONDO}
 GetDlgItem $0 $HWNDPARENT 1256
 ShowWindow $0 0
 GetDlgItem $0 $HWNDPARENT 1028
 ShowWindow $0 0
 ; Líneas claras de separación del tema clásico.
 GetDlgItem $0 $HWNDPARENT 1035
 ShowWindow $0 0
 GetDlgItem $0 $HWNDPARENT 1036
 ShowWindow $0 0
FunctionEnd
; Pone la imagen hecha para el tamaño del hueco, sin salirse de él.
Function ${un}Lado
 GetDlgItem $0 $HWNDPARENT 1045
 ShowWindow $0 0
 Exch $0
 System::Call '*(i,i,i,i) p .r1'
 System::Call 'user32::GetClientRect(p r0, p r1)'
 System::Call '*$1(i,i,i .r2,i .r3)'
 System::Free $1
 InitPluginsDir
 ${If} $2 <= 209
  File "/oname=$PLUGINSDIR\lado.bmp" "lado191.bmp"
 ${ElseIf} $2 <= 233
  File "/oname=$PLUGINSDIR\lado.bmp" "lado215.bmp"
 ${ElseIf} $2 <= 257
  File "/oname=$PLUGINSDIR\lado.bmp" "lado239.bmp"
 ${ElseIf} $2 <= 281
  File "/oname=$PLUGINSDIR\lado.bmp" "lado263.bmp"
 ${ElseIf} $2 <= 305
  File "/oname=$PLUGINSDIR\lado.bmp" "lado287.bmp"
 ${ElseIf} $2 <= 329
  File "/oname=$PLUGINSDIR\lado.bmp" "lado311.bmp"
 ${ElseIf} $2 <= 352
  File "/oname=$PLUGINSDIR\lado.bmp" "lado334.bmp"
 ${ElseIf} $2 <= 376
  File "/oname=$PLUGINSDIR\lado.bmp" "lado358.bmp"
 ${ElseIf} $2 <= 400
  File "/oname=$PLUGINSDIR\lado.bmp" "lado382.bmp"
 ${ElseIf} $2 <= 448
  File "/oname=$PLUGINSDIR\lado.bmp" "lado430.bmp"
 ${ElseIf} $2 <= 496
  File "/oname=$PLUGINSDIR\lado.bmp" "lado478.bmp"
 ${ElseIf} $2 <= 544
  File "/oname=$PLUGINSDIR\lado.bmp" "lado526.bmp"
 ${Else}
  File "/oname=$PLUGINSDIR\lado.bmp" "lado573.bmp"
 ${EndIf}
 ; SS_CENTERIMAGE: Windows recorta la imagen en vez de agrandar el control.
 ${NSD_AddStyle} $0 0x200
 SetCtlColors $0 ${TINTA} ${FONDO}
 ${NSD_SetImage} $0 "$PLUGINSDIR\lado.bmp" $Imagen
 ; Mismo tamaño que tenía y siempre por debajo de los textos y la casilla.
 System::Call 'user32::SetWindowPos(p r0, p 1, i 0, i 0, i r2, i r3, i 0x12)'
 Pop $0
FunctionEnd
; Deja sitio a la casilla bajo el texto de la portada.
Function ${un}Hueco
 System::Call '*(i 0,i 0,i 205,i 95) p .r1'
 System::Call 'user32::MapDialogRect(p $mui.WelcomePage, p r1)'
 System::Call '*$1(i,i,i .r2,i .r3)'
 System::Free $1
 System::Call 'user32::SetWindowPos(p $mui.WelcomePage.Text, p 0, i 0, i 0, i r2, i r3, i 0x16)'
FunctionEnd
; En la última página solo tiene sentido un botón.
Function ${un}SoloCerrar
 GetDlgItem $0 $HWNDPARENT 1
 ShowWindow $0 5
 GetDlgItem $0 $HWNDPARENT 3
 ShowWindow $0 0
 GetDlgItem $0 $HWNDPARENT 2
 ShowWindow $0 0
FunctionEnd
; Sin el tema de Windows, la casilla respeta el color del texto.
Function ${un}Clara
 Exch $0
 System::Call 'uxtheme::SetWindowTheme(p r0, w " ", w " ")'
 SetCtlColors $0 ${TINTA} ${FONDO}
 Pop $0
FunctionEnd
Function ${un}Progreso
 ${For} $2 1 3
  GetDlgItem $1 $HWNDPARENT $2
  ShowWindow $1 0
 ${Next}
 GetDlgItem $1 $HWNDPARENT 1035
 ShowWindow $1 0
 GetDlgItem $1 $HWNDPARENT 1028
 ShowWindow $1 0
 GetDlgItem $1 $HWNDPARENT 1256
 ShowWindow $1 0
 FindWindow $0 "#32770" "" $HWNDPARENT
 SetCtlColors $0 ${TINTA} ${FONDO}
 GetDlgItem $1 $0 1006
 SetCtlColors $1 ${SUAVE} ${FONDO}
 GetDlgItem $1 $0 1027
 ShowWindow $1 0
FunctionEnd
!macroend
!insertmacro COMUN ""
!insertmacro COMUN "un."

Function .onInit
 ${IfNot} ${RunningX64}
 ${OrIfNot} ${AtLeastWin10}
  MessageBox MB_ICONSTOP "$(VIEJO)" /SD IDOK
  Abort
 ${EndIf}
 StrCpy $Escritorio 1
 ; En una actualización respeta si el usuario quitó el icono.
 ReadRegStr $0 HKCU "Software\RustClean" "Carpeta"
 ${If} $0 != ""
 ${AndIfNot} ${FileExists} "$DESKTOP\RustClean.lnk"
  StrCpy $Escritorio 0
 ${EndIf}
 ${If} ${Silent}
  Call Abierta
 ${EndIf}
FunctionEnd
Function Bienvenida
 Call Hueco
 Push $mui.WelcomePage.Image
 Call Lado
 GetDlgItem $0 $HWNDPARENT 1
 SendMessage $0 ${WM_SETTEXT} 0 "STR:$(INSTALAR)"
 ${NSD_CreateCheckbox} 120u 166u 195u 12u "$(ICONO)"
 Pop $Casilla
 Push $Casilla
 Call Clara
 ${NSD_SetState} $Casilla $Escritorio
FunctionEnd
Function BienvenidaSalir
 ${NSD_GetState} $Casilla $Escritorio
 Call Abierta
FunctionEnd
Function Final
 Call SoloCerrar
 Push $mui.FinishPage.Image
 Call Lado
 Push $mui.FinishPage.Run
 Call Clara
FunctionEnd

Section
 !insertmacro MUI_HEADER_TEXT "$(PROG_T)" "$(PROG_X)"
 SetOutPath "$INSTDIR"
 File "/oname=RustClean.exe" "${EXE}"
 File "..\THIRD_PARTY.txt"
 File "/oname=LICENSE.txt" "..\LICENSE"
 WriteUninstaller "$INSTDIR\Desinstalar.exe"
 CreateShortcut "$SMPROGRAMS\RustClean.lnk" "$INSTDIR\RustClean.exe"
 ${If} $Escritorio = 1
  CreateShortcut "$DESKTOP\RustClean.lnk" "$INSTDIR\RustClean.exe"
 ${Else}
  Delete "$DESKTOP\RustClean.lnk"
 ${EndIf}
 WriteRegStr HKCU "Software\RustClean" "Carpeta" "$INSTDIR"
 WriteRegStr HKCU "${CLAVE}" "DisplayName" "RustClean"
 WriteRegStr HKCU "${CLAVE}" "DisplayVersion" "${VER}"
 WriteRegStr HKCU "${CLAVE}" "DisplayIcon" "$INSTDIR\RustClean.exe"
 WriteRegStr HKCU "${CLAVE}" "Publisher" "RUST_SOLUTIONS"
 WriteRegStr HKCU "${CLAVE}" "InstallLocation" "$INSTDIR"
 WriteRegStr HKCU "${CLAVE}" "UninstallString" '"$INSTDIR\Desinstalar.exe"'
 WriteRegStr HKCU "${CLAVE}" "QuietUninstallString" '"$INSTDIR\Desinstalar.exe" /S'
 WriteRegDWORD HKCU "${CLAVE}" "NoModify" 1
 WriteRegDWORD HKCU "${CLAVE}" "NoRepair" 1
!ifdef PAUSA
 Sleep 4000
!endif
 SectionGetSize 0 $0
 WriteRegDWORD HKCU "${CLAVE}" "EstimatedSize" $0
SectionEnd

Function un.onInit
 StrCpy $Escritorio 0
 ${If} ${Silent}
  Call un.Abierta
 ${EndIf}
FunctionEnd
Function un.Bienvenida
 Call un.Hueco
 Push $mui.WelcomePage.Image
 Call un.Lado
 GetDlgItem $0 $HWNDPARENT 1
 SendMessage $0 ${WM_SETTEXT} 0 "STR:$(QUITAR)"
 ${NSD_CreateCheckbox} 120u 150u 195u 26u "$(BORRAR)"
 Pop $Casilla
 ${NSD_AddStyle} $Casilla ${BS_MULTILINE}|${BS_TOP}
 Push $Casilla
 Call un.Clara
FunctionEnd
Function un.BienvenidaSalir
 ${NSD_GetState} $Casilla $Escritorio
 Call un.Abierta
FunctionEnd
Function un.Final
 Call un.SoloCerrar
 Push $mui.FinishPage.Image
 Call un.Lado
 ${If} $Escritorio = 0
 ${AndIf} ${FileExists} "${DATOS}\*.*"
  SendMessage $mui.FinishPage.Text ${WM_SETTEXT} 0 "STR:$(UNFIN_Q)"
 ${EndIf}
FunctionEnd
Section un.
 !insertmacro MUI_HEADER_TEXT "$(UNPROG_T)" "$(PROG_X)"
 Delete "$INSTDIR\RustClean.exe"
 Delete "$INSTDIR\THIRD_PARTY.txt"
 Delete "$INSTDIR\LICENSE.txt"
 Delete "$INSTDIR\Desinstalar.exe"
 RMDir "$INSTDIR"
 Delete "$SMPROGRAMS\RustClean.lnk"
 Delete "$DESKTOP\RustClean.lnk"
 ; Solo lo que escribe RustClean, y solo si se ha marcado la casilla.
 ${If} $Escritorio = 1
  RMDir /r "${DATOS}\Quarantine"
  Delete "${DATOS}\ajustes.txt"
  Delete "${DATOS}\historial.txt"
  RMDir "${DATOS}"
 ${EndIf}
 DeleteRegKey HKCU "${CLAVE}"
 DeleteRegKey HKCU "Software\RustClean"
SectionEnd
