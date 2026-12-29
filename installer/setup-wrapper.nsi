Unicode true
Name "GearDot"
Caption "GearDot Setup"
OutFile "GearDot-Setup-x64.exe"
Icon "GearDot.ico"
RequestExecutionLevel user
SetCompressor /SOLID lzma
InstallDir "$LOCALAPPDATA\Programs\GearDot"
ShowInstDetails show

!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "nsDialogs.nsh"
!include "FileFunc.nsh"

!ifndef VERSION
!error "Pass -DVERSION"
!endif
!ifndef PRODUCT_CODE
!error "Pass the embedded MSI product code with -DPRODUCT_CODE"
!endif

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "GearDot"
VIAddVersionKey "FileDescription" "GearDot Setup for Windows x64"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "CompanyName" "Ahmed Gaber"
VIAddVersionKey "LegalCopyright" "Copyright (c) 2026 Ahmed Gaber"

Var Mode
Var RepairChoice
Var Installer
Var LogFile
Var Result
Var LaunchChoice
Var DetailButton
Var DetailText
Var DetailsVisible
; Set by /UPDATE, which GearDot passes when it updates itself: wait until it has closed, show
; only the progress page, and open GearDot again.
Var Update
; 1 when Setup closed a running GearDot.
Var WasRunning

!define MUI_ICON "GearDot.ico"
!define MUI_ABORTWARNING
!define MUI_PAGE_CUSTOMFUNCTION_PRE NewInstallOnly
!insertmacro MUI_PAGE_WELCOME
Page custom MaintenancePage MaintenanceLeave
!define MUI_PAGE_CUSTOMFUNCTION_PRE NewInstallOnly
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
Page custom CompletePage CompleteLeave
!insertmacro MUI_LANGUAGE "English"

Function .onInit
    SetShellVarContext current
    SetRegView 64
    StrCpy $Installer "$WINDIR\Sysnative\msiexec.exe"
    ${IfNot} ${FileExists} "$Installer"
        MessageBox MB_ICONSTOP "GearDot requires 64-bit Windows." /SD IDOK
        SetErrorLevel 1633
        Abort
    ${EndIf}

    ReadRegStr $0 HKCU "Software\GearDot" "InstallFolder"
    ${If} $0 != ""
        StrCpy $INSTDIR $0
    ${EndIf}
    ${GetParameters} $0
    ClearErrors
    ${GetOptions} $0 "/UPDATE" $1
    ${IfNot} ${Errors}
        StrCpy $Update 1
        SetAutoClose true
    ${EndIf}

    StrCpy $Mode "install"
    System::Call 'msi::MsiQueryProductStateW(w "${PRODUCT_CODE}") i.r0'
    ${If} $0 == 5
        StrCpy $Mode "repair"
    ${EndIf}
FunctionEnd

Function NewInstallOnly
    ${If} $Mode != "install"
    ${OrIf} $Update == 1
        Abort
    ${EndIf}
FunctionEnd

Function CompletePage
    ${If} $Update == 1
        Abort
    ${EndIf}
    !insertmacro MUI_HEADER_TEXT "Setup complete" "Review the result or open the installation log."
    nsDialogs::Create 1018
    Pop $0
    ${If} $0 == error
        Abort
    ${EndIf}
    GetDlgItem $0 $HWNDPARENT 1
    SendMessage $0 ${WM_SETTEXT} 0 "STR:&Finish"
    StrCpy $LaunchChoice ""
    StrCpy $2 "GearDot ${VERSION} was installed."
    ${If} $Mode == "repair"
        StrCpy $2 "GearDot ${VERSION} was repaired."
    ${ElseIf} $Mode == "remove"
        StrCpy $2 "GearDot ${VERSION} was uninstalled."
    ${EndIf}
    ${If} $Result == 3010
        StrCpy $2 "Restart Windows to finish the operation."
    ${EndIf}
    ${NSD_CreateLabel} 0 4u 100% 19u "$2"
    Pop $0
    ${If} $Mode != "remove"
    ${AndIf} $Result == 0
        ${NSD_CreateCheckbox} 0 26u 100% 13u "&Launch GearDot"
        Pop $LaunchChoice
        ${If} $WasRunning == 1
            ${NSD_Check} $LaunchChoice
        ${EndIf}
    ${EndIf}
    ${NSD_CreateButton} 0 48u 76u 15u "Show &details"
    Pop $DetailButton
    ${NSD_OnClick} $DetailButton ToggleSetupDetails
    ${NSD_CreateButton} 82u 48u 76u 15u "Open &log"
    Pop $0
    ${NSD_OnClick} $0 OpenSetupLog
    ${IfNot} ${FileExists} "$LogFile"
        EnableWindow $0 0
    ${EndIf}
    ${NSD_CreateLabel} 0 70u 100% 64u "Version: ${VERSION}$\r$\nAction: $Mode$\r$\nWindows Installer result: $Result$\r$\nFolder: $INSTDIR"
    Pop $DetailText
    ShowWindow $DetailText ${SW_HIDE}
    StrCpy $DetailsVisible 0
    nsDialogs::Show
FunctionEnd

Function ToggleSetupDetails
    Pop $0
    ${If} $DetailsVisible == 0
        ShowWindow $DetailText ${SW_SHOW}
        ${NSD_SetText} $DetailButton "Hide &details"
        StrCpy $DetailsVisible 1
    ${Else}
        ShowWindow $DetailText ${SW_HIDE}
        ${NSD_SetText} $DetailButton "Show &details"
        StrCpy $DetailsVisible 0
    ${EndIf}
FunctionEnd

Function OpenSetupLog
    Pop $0
    ExecShell "open" "$SYSDIR\notepad.exe" '"$LogFile"'
FunctionEnd

Function CompleteLeave
    ${If} $LaunchChoice != ""
        ${NSD_GetState} $LaunchChoice $0
        ${If} $0 == ${BST_CHECKED}
            Exec '"$INSTDIR\GearDot.exe"'
        ${EndIf}
    ${EndIf}
FunctionEnd

Function MaintenancePage
    ${If} $Mode == "install"
    ${OrIf} $Update == 1
        Abort
    ${EndIf}
    !insertmacro MUI_HEADER_TEXT "Maintain GearDot" "Choose an action and click Next."
    nsDialogs::Create 1018
    Pop $0
    ${If} $0 == error
        Abort
    ${EndIf}
    ${NSD_CreateRadioButton} 0 12u 100% 12u "&Repair GearDot"
    Pop $RepairChoice
    ${NSD_CreateLabel} 12u 28u 95% 18u "Restore missing or damaged program files."
    Pop $0
    ${NSD_CreateRadioButton} 0 56u 100% 12u "&Uninstall GearDot"
    Pop $0
    ${If} $Mode == "remove"
        ${NSD_Check} $0
    ${Else}
        ${NSD_Check} $RepairChoice
    ${EndIf}
    ${NSD_CreateLabel} 12u 72u 95% 18u "Remove GearDot and its shortcuts."
    Pop $0
    nsDialogs::Show
FunctionEnd

Function MaintenanceLeave
    ${NSD_GetState} $RepairChoice $0
    StrCpy $Mode "repair"
    ${If} $0 != ${BST_CHECKED}
        MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "Uninstall GearDot from this computer?" IDYES +2
        Abort
        StrCpy $Mode "remove"
    ${EndIf}
FunctionEnd

; Windows does not let a running program's file be opened for writing.
!macro WaitUntilClosed FILE
    ${If} ${FileExists} "$INSTDIR\${FILE}"
        ${Do}
            ClearErrors
            FileOpen $0 "$INSTDIR\${FILE}" a
            ${IfNot} ${Errors}
                FileClose $0
                ${ExitDo}
            ${EndIf}
            ${If} $1 >= 160
                ${ExitDo}
            ${EndIf}
            IntOp $1 $1 + 1
            Sleep 250
        ${Loop}
    ${EndIf}
!macroend

; Waits up to 40 seconds. $1 counts the tries.
Function WaitForGearDot
    DetailPrint "Waiting for GearDot to close..."
    StrCpy $1 0
    !insertmacro WaitUntilClosed "GearDot.exe"
    !insertmacro WaitUntilClosed "GearDot-DeviceProbe.exe"
    !insertmacro WaitUntilClosed "HeadsetControl.exe"
FunctionEnd

; $0 is 0 when no GearDot runs. The names here and below are in src/runtime.rs.
Function FindGearDot
    System::Call 'kernel32::OpenMutexW(i 1, i 0, w "Local\WirelessBatteryMonitor.Tray") p.r0'
    ${If} $0 != 0
        System::Call 'kernel32::CloseHandle(p r0)'
    ${EndIf}
FunctionEnd

; Asks a running GearDot to exit and waits up to 15 seconds. The MSI closes one that stays,
; such as 1.1.0, which does not know this request.
Function CloseGearDot
    Call FindGearDot
    ${If} $0 == 0
        Return
    ${EndIf}
    StrCpy $WasRunning 1
    DetailPrint "Closing GearDot..."
    System::Call 'kernel32::OpenEventW(i 2, i 0, w "Local\GearDot.ExitForUpdate") p.r1'
    ${If} $1 == 0
        Return
    ${EndIf}
    System::Call 'kernel32::SetEvent(p r1)'
    System::Call 'kernel32::CloseHandle(p r1)'
    StrCpy $1 0
    ${Do}
        Sleep 250
        Call FindGearDot
        IntOp $1 $1 + 1
        ${If} $1 >= 60
            ${ExitDo}
        ${EndIf}
    ${LoopUntil} $0 == 0
    ; It lets go of its files right after that.
    Sleep 500
FunctionEnd

; Leaves GearDot running, as Setup found it.
Function ReopenGearDot
    ${If} $WasRunning == 1
    ${AndIf} $Mode != "remove"
        SetOutPath "$INSTDIR"
        Exec '"$INSTDIR\GearDot.exe" --background'
    ${EndIf}
FunctionEnd

Function OpenGearDot
    SetOutPath "$INSTDIR"
    Exec '"$INSTDIR\GearDot.exe"'
FunctionEnd

Section
    ${If} $Update == 1
        Call WaitForGearDot
        ${If} $1 >= 160
            MessageBox MB_ICONSTOP "GearDot did not close, so it was not updated. Exit it from its icon next to the clock and try again." /SD IDOK
            SetErrorLevel 1618
            Call OpenGearDot
            Quit
        ${EndIf}
    ${Else}
        Call CloseGearDot
    ${EndIf}
    InitPluginsDir
    SetOutPath "$PLUGINSDIR"
    File "GearDot-Setup-x64.msi"
    StrCpy $LogFile "$TEMP\GearDot-Setup.log"

    ${If} $Mode == "remove"
        StrCpy $1 '/x "${PRODUCT_CODE}"'
        DetailPrint "Uninstalling GearDot..."
    ${ElseIf} $Mode == "repair"
        StrCpy $1 '/i "$PLUGINSDIR\GearDot-Setup-x64.msi" REINSTALL=ALL REINSTALLMODE=amus'
        DetailPrint "Repairing GearDot..."
    ${Else}
        StrCpy $0 $INSTDIR
        StrCpy $2 $0 1 -1
        ${If} $2 == "\"
            StrCpy $0 "$0\"
        ${EndIf}
        StrCpy $1 '/i "$PLUGINSDIR\GearDot-Setup-x64.msi" INSTALLFOLDER="$0"'
        DetailPrint "Installing GearDot..."
    ${EndIf}

    ClearErrors
    ExecWait '"$Installer" $1 /qn /norestart /L*v "$LogFile"' $Result
    ${If} ${Errors}
        StrCpy $Result 1
    ${EndIf}
    ${If} $Result == 3010
        SetErrorLevel 3010
        DetailPrint "Restart Windows to complete the operation."
    ${ElseIf} $Result != 0
        MessageBox MB_ICONSTOP "GearDot Setup could not finish (code $Result). See $LogFile." /SD IDOK
        SetErrorLevel $Result
        ${If} $Update == 1
            ; Windows Installer has put the previous version back.
            Call OpenGearDot
            Quit
        ${EndIf}
        Call ReopenGearDot
        Abort
    ${EndIf}
    ${If} $Update == 1
        Call OpenGearDot
    ${ElseIf} ${Silent}
        ; The wizard has a Launch GearDot box instead.
        Call ReopenGearDot
    ${EndIf}
SectionEnd
