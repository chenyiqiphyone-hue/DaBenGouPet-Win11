; This page runs only after installation succeeds. All choices are independent.
Var DogFinishDialog
Var DogDesktopChoice
Var DogAutostartChoice
Var DogRunChoice
Var DogChoiceState

Page custom DogFinishShow DogFinishLeave

Function DogFinishShow
  ${If} $PassiveMode = 1
  ${OrIf} ${Silent}
    Abort
  ${EndIf}
  !insertmacro MUI_HEADER_TEXT "安装完成" "选择大笨狗的启动方式"
  nsDialogs::Create 1018
  Pop $DogFinishDialog
  ${If} $DogFinishDialog == error
    Abort
  ${EndIf}
  ${NSD_CreateLabel} 0 0 100% 30u "大笨狗已经安装好了。下方选项可分别选择，以后也能在软件设置中调整开机启动。"
  Pop $0
  ${NSD_CreateCheckbox} 0 42u 100% 14u "创建桌面快捷方式"
  Pop $DogDesktopChoice
  ${NSD_Check} $DogDesktopChoice
  ${NSD_CreateCheckbox} 0 68u 100% 14u "开机自动启动"
  Pop $DogAutostartChoice
  ${NSD_Uncheck} $DogAutostartChoice
  ${NSD_CreateCheckbox} 0 94u 100% 14u "立即运行大笨狗"
  Pop $DogRunChoice
  ${NSD_Check} $DogRunChoice
  GetDlgItem $0 $HWNDPARENT 1
  SendMessage $0 ${WM_SETTEXT} 0 "STR:完成"
  GetDlgItem $0 $HWNDPARENT 3
  EnableWindow $0 0
  nsDialogs::Show
FunctionEnd

Function DogFinishLeave
  ${NSD_GetState} $DogDesktopChoice $DogChoiceState
  ${If} $DogChoiceState = ${BST_CHECKED}
    Call CreateOrUpdateDesktopShortcut
  ${EndIf}
  ${NSD_GetState} $DogAutostartChoice $DogChoiceState
  ${If} $DogChoiceState = ${BST_CHECKED}
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "BigDumbDog" '"$INSTDIR\${MAINBINARYNAME}.exe"'
  ${Else}
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "BigDumbDog"
  ${EndIf}
  ${NSD_GetState} $DogRunChoice $DogChoiceState
  ${If} $DogChoiceState = ${BST_CHECKED}
    Call RunMainBinary
  ${EndIf}
FunctionEnd
