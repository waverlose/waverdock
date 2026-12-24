#define Ver GetVersionNumbersString("..\WaverDock.exe")
#define ProductVer GetStringFileInfo("..\WaverDock.exe", "ProductVersion")
[Setup]
AppId=WaverDock.Desktop.61C248D3
AppName=WaverDock
AppVersion={#ProductVer}
VersionInfoVersion={#Ver}
AppPublisher=WaverDock
ArchitecturesAllowed=x64compatible
MinVersion=10.0
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\WaverDock
DisableDirPage=no
DisableProgramGroupPage=yes
DisableReadyPage=yes
WizardStyle=modern
SetupIconFile=WaverDock.ico
UninstallDisplayIcon={app}\WaverDock.exe
OutputDir=..\素材
OutputBaseFilename=WaverDock-Setup-{#ProductVer}-x64
Compression=lzma2
SolidCompression=yes
#ifdef TestBuild
AppMutex=WaverDock.TestOnly
CreateUninstallRegKey=no
UsePreviousAppDir=no
#else
Uninstallable=not PortableUpdate
CreateUninstallRegKey=not PortableUpdate
UsePreviousAppDir=yes
UsePreviousTasks=yes
#endif
; Close only the matching instance in PrepareToInstall, never kill a process.
CloseApplications=no
RestartApplications=no

[Tasks]
Name: desktopicon; Description: "创建桌面快捷方式"

[Files]
Source: "ui\*.bmp"; Flags: dontcopy
Source: "..\WaverDock.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
#ifndef TestBuild
Name: "{userprograms}\WaverDock"; Filename: "{app}\WaverDock.exe"; WorkingDir: "{app}"; Check: not PortableUpdate
Name: "{userdesktop}\WaverDock"; Filename: "{app}\WaverDock.exe"; WorkingDir: "{app}"; Tasks: desktopicon; Check: not PortableUpdate
#else
Name: "{app}\WaverDock"; Filename: "{app}\WaverDock.exe"; WorkingDir: "{app}"
#endif

[Run]
Filename: "{app}\WaverDock.exe"; WorkingDir: "{app}"; Flags: nowait skipifnotsilent; Check: RestartAfterUpdate
Filename: "{app}\WaverDock.exe"; WorkingDir: "{app}"; Description: "启动 WaverDock"; Flags: nowait postinstall skipifsilent; Check: DockStopped

[Messages]
SetupAppTitle=安装
SetupWindowTitle=安装 %1
ButtonNext=下一步
ButtonWizardBrowse=浏览…
ButtonBrowse=浏览…
ButtonNewFolder=新建文件夹
BrowseDialogTitle=选择文件夹
BrowseDialogLabel=请选择安装目录，然后点击「确定」。
WizardSelectDir=选择安装位置
SelectDirDesc=将 WaverDock 安装到哪里？
SelectDirLabel3=安装目录
SelectDirBrowseLabel=直接输入路径，或点击「浏览」选择文件夹。请选择当前用户可写的目录。
DiskSpaceMBLabel=至少需要 [mb] MB 可用空间。
DiskSpaceGBLabel=至少需要 [gb] GB 可用空间。
DirExistsTitle=文件夹已存在
DirExists=文件夹已存在，是否继续安装到此位置？%n%n%1
DirDoesntExistTitle=创建文件夹
DirDoesntExist=是否创建以下文件夹？%n%n%1
DirNameTooLong=文件夹名称或路径过长。
InvalidPath=请输入完整的安装路径，例如 D:\Apps\WaverDock。
BadDirName32=文件夹名称不能包含以下字符：%n%n%1
WizardReady=确认安装
ReadyLabel1=即将安装 WaverDock。
ReadyLabel2a=点击「安装」继续，或点击「上一步」修改选项。
ReadyLabel2b=点击「安装」继续。
ReadyMemoDir=安装位置：
ReadyMemoGroup=开始菜单：
ReadyMemoTasks=附加选项：
ButtonInstall=安装
ButtonBack=上一步
ButtonOK=确定
ButtonCancel=取消
ButtonFinish=完成
ButtonYes=是
ButtonNo=否
WizardSelectTasks=安装 WaverDock
SelectTasksDesc=为当前用户安装，无需管理员权限。
SelectTasksLabel2=安装后可从开始菜单启动 WaverDock。
WizardPreparing=准备安装
WizardInstalling=正在安装
InstallingLabel=正在安装 [name]，请稍候。
StatusCreateDirs=正在创建目录…
StatusExtractFiles=正在写入程序文件…
StatusCreateIcons=正在创建快捷方式…
StatusSavingUninstall=正在保存卸载信息…
StatusRunProgram=即将完成…
FinishedHeadingLabel=WaverDock 已安装
FinishedLabel=可从开始菜单启动 WaverDock。若便携版仍在运行，请先在托盘右键选择「退出 WaverDock」。
ClickFinish=点击「完成」关闭安装程序。
ExitSetupTitle=退出安装
ExitSetupMessage=安装尚未完成。确定退出吗？
UninstallAppTitle=卸载
UninstallAppFullTitle=卸载 %1
ConfirmUninstall=确定卸载 %1 吗？设置、固定应用和个人数据将保留。
UninstallStatusLabel=正在卸载 %1，请稍候。
UninstalledAll=%1 已卸载。
UninstalledMost=%1 已卸载。部分文件未移除。
UninstallDisplayNameMarkCurrentUser=当前用户

[Code]
function DockStopped: Boolean;
begin
  Result := FindWindowByClassName('DriftDock.v01') = 0;
end;

function OnlineUpdate: Boolean;
begin
  Result := WizardSilent and (ExpandConstant('{param:WDUPDATE|0}') = '1');
end;

function PortableUpdate: Boolean;
begin
  Result := OnlineUpdate and (ExpandConstant('{param:WDPORTABLE|0}') = '1');
end;

function RestartAfterUpdate: Boolean;
begin
  Result := OnlineUpdate and DockStopped;
end;

function WindowProcess(Wnd: HWND; var Pid: Cardinal): Cardinal;
  external 'GetWindowThreadProcessId@user32.dll stdcall';
function OpenDock(Access: Cardinal; Inherit: Boolean; Pid: Cardinal): THandle;
  external 'OpenProcess@kernel32.dll stdcall';
function ImageName(Process: THandle; Flags: Cardinal; Path: String; var Length: Cardinal): Boolean;
  external 'QueryFullProcessImageNameW@kernel32.dll stdcall';
function WaitDock(Process: THandle; Timeout: Cardinal): Cardinal;
  external 'WaitForSingleObject@kernel32.dll stdcall';
procedure ReleaseDock(Process: THandle);
  external 'CloseHandle@kernel32.dll stdcall';

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Dock: HWND;
  Pid, CheckPid, N: Cardinal;
  Process: THandle;
  Target, Path: String;
begin
  Result := '';
  Target := ExpandConstant('{app}\WaverDock.exe');
  if not FileExists(Target) then Exit;
  Dock := FindWindowByClassName('DriftDock.v01');
  if Dock = 0 then Exit;
  Result := '请先保存工作并从系统托盘退出 WaverDock，然后重试。';
  if WindowProcess(Dock, Pid) = 0 then Exit;
  Process := OpenDock($101000, False, Pid);
  if Process = 0 then Exit;
  try
    N := 32768;
    SetLength(Path, N);
    if not ImageName(Process, 0, Path, N) then Exit;
    SetLength(Path, N);
    if CompareText(Path, Target) <> 0 then begin
      Result := '';
      Exit;
    end;
    if FindWindowByClassName('WaverDock.Memo.Host') <> 0 then begin
      Result := '请先保存并关闭备忘录，再重试升级。';
      Exit;
    end;
    if not WizardSilent then
      if MsgBox('升级需要退出正在运行的 WaverDock。请先保存贴图等临时内容。' + #13#10 +
                '设置、固定应用和已保存的备忘录会保留。现在退出并升级吗？',
                mbConfirmation, MB_YESNO) <> IDYES then Exit;
    if WindowProcess(Dock, CheckPid) = 0 then begin
      if WaitDock(Process, 1000) = 0 then Result := '';
      Exit;
    end;
    if CheckPid <> Pid then Exit;
    PostMessage(Dock, $0010, 0, 0);
    if WaitDock(Process, 5000) = 0 then Result := '';
  finally
    ReleaseDock(Process);
  end;
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
var Cmd, Key: String;
begin
  if Step <> usUninstall then Exit;
  Key := 'Software\Microsoft\Windows\CurrentVersion\Run';
  if RegQueryStringValue(HKCU, Key, 'WaverDock', Cmd) then
    if CompareText(Cmd, ExpandConstant('"{app}\WaverDock.exe" --background')) = 0 then
      RegDeleteValue(HKCU, Key, 'WaverDock');
end;


var
 P:TPanel;
 Base,Opts,Choose,OnBtn,OffBtn,Go,Done,Launch,Cross,Mini:TBitmapImage;
 PathBox:TNewEdit;
 Title,Info,VerLabel:TNewStaticText;
 Bar:TNewProgressBar;
 Link:Boolean;
function RR(L,T,R,B,W,H:Integer):Integer; external 'CreateRoundRectRgn@gdi32.dll stdcall';
function Region(W:HWND; R:Integer; Redraw:Boolean):Integer; external 'SetWindowRgn@user32.dll stdcall';
procedure ReleaseMouse; external 'ReleaseCapture@user32.dll stdcall';
function MinWnd(W:HWND; Cmd:Integer):Boolean; external 'ShowWindow@user32.dll stdcall';
function Hook(W:HWND; Callback,ID,Data:LongInt):Boolean; external 'SetWindowSubclass@comctl32.dll stdcall';
function ForwardMsg(W:HWND; M:Cardinal; A,B:LongInt):LongInt; external 'DefSubclassProc@comctl32.dll stdcall';
function PanelProc(W:HWND; M:Cardinal; A,B,ID,Data:LongInt):LongInt;
begin
 if (M=$201) and ((B shr 16)<ScaleY(92)) and ((B and $FFFF)<ScaleX(480)) then begin
   ReleaseMouse;SendMessage(WizardForm.Handle,$A1,2,0);Result:=0;
 end else Result:=ForwardMsg(W,M,A,B);
end;
procedure Act(Sender:TObject);
begin
 if Sender=Mini then MinWnd(WizardForm.Handle,6)
 else if Sender=Cross then WizardForm.Close
 else if Sender=Choose then begin
   WizardForm.DirEdit.Text:=PathBox.Text;
   WizardForm.DirBrowseButton.OnClick(WizardForm.DirBrowseButton);
   PathBox.Text:=WizardForm.DirEdit.Text;
 end else if (Sender=OnBtn) or (Sender=OffBtn) then begin
   Link:=not Link; OnBtn.Visible:=Link; OffBtn.Visible:=not Link;
   if Link then WizardSelectTasks('desktopicon') else WizardSelectTasks('!desktopicon');
 end else begin
   if Sender=Go then begin
     WizardForm.DirEdit.Text:=PathBox.Text;
     if Link then WizardSelectTasks('desktopicon') else WizardSelectTasks('!desktopicon');
   end;
   WizardForm.NextButton.OnClick(WizardForm.NextButton);
 end;
end;
function Tile(Id:String; X,Y,W,H:Integer):TBitmapImage;
begin
 Result:=TBitmapImage.Create(WizardForm);
 Result.Parent:=P;
 Result.SetBounds(ScaleX(X),ScaleY(Y),ScaleX(W),ScaleY(H));
 ExtractTemporaryFile(Id+'.bmp');
 Result.Bitmap.LoadFromFile(ExpandConstant('{tmp}\')+Id+'.bmp');
 Result.Stretch:=True;
 if (Id<>'base') and (Id<>'options') then begin Result.Cursor:=crHand;Result.OnClick:=@Act;end;
end;
function LabelAt(X,Y,Size:Integer; S:String):TNewStaticText;
begin
 Result:=TNewStaticText.Create(WizardForm);
 Result.Parent:=P;
 Result.Font.Name:='Microsoft YaHei UI';
 Result.Font.Size:=Size;
 Result.Font.Color:=$BDB5B5;
 Result.Color:=$201D1D;
 Result.Caption:=S;
 Result.Left:=ScaleX(X);Result.Top:=ScaleY(Y);
end;
procedure SyncPath(Sender:TObject);
begin
 WizardForm.DirEdit.Text:=PathBox.Text;
end;
procedure InitializeWizard;
begin
 if WizardSilent then Exit;
 WizardForm.BorderStyle:=bsNone;
 WizardForm.ClientWidth:=ScaleX(600);
 WizardForm.ClientHeight:=ScaleY(400);
 WizardForm.Position:=poScreenCenter;
 Region(WizardForm.Handle,RR(0,0,WizardForm.Width+1,WizardForm.Height+1,ScaleX(32),ScaleY(32)),True);
 P:=TPanel.Create(WizardForm); P.Parent:=WizardForm;
 P.SetBounds(0,0,WizardForm.ClientWidth,WizardForm.ClientHeight);
 Hook(P.Handle,CreateCallback(@PanelProc),1,0);
 P.BevelOuter:=bvNone; P.Color:=$201D1D;
 Base:=Tile('base',0,0,600,400);
 VerLabel:=LabelAt(188,35,9,'{#ProductVer}');
 Opts:=Tile('options',40,120,520,180);
 Mini:=Tile('min',490,26,36,36);
 Cross:=Tile('close',530,26,36,36);
 Choose:=Tile('browse',476,175,74,34);
 OnBtn:=Tile('switch1',512,246,48,32);
 OffBtn:=Tile('switch0',512,246,48,32);
 Go:=Tile('install',368,322,192,44);
 Done:=Tile('finish',368,322,192,44);
 Launch:=Tile('open',368,322,192,44);
 Title:=LabelAt(40,146,17,'正在安装'); Title.Font.Color:=$F7F3F3;
 Info:=LabelAt(40,208,10,'');
 PathBox:=TNewEdit.Create(WizardForm); PathBox.Parent:=P;
 PathBox.BorderStyle:=bsNone; PathBox.Color:=$2D2929;
 PathBox.Font.Name:='Microsoft YaHei UI';PathBox.Font.Size:=10;
 PathBox.Font.Color:=$F7F3F3;
 PathBox.SetBounds(ScaleX(56),ScaleY(182),ScaleX(406),ScaleY(24));
 PathBox.Text:=WizardForm.DirEdit.Text;
 PathBox.OnChange:=@SyncPath;
 Bar:=TNewProgressBar.Create(WizardForm);Bar.Parent:=P;
 Bar.SetBounds(ScaleX(40),ScaleY(243),ScaleX(520),ScaleY(5));
 Link:=True;
end;
function ShouldSkipPage(PageID:Integer):Boolean;
begin Result:=PageID=wpSelectTasks; end;
function NextButtonClick(PageID:Integer):Boolean;
begin
 Result:=True;
 if not WizardSilent and (PageID=wpSelectDir) then WizardForm.DirEdit.Text:=PathBox.Text;
end;
procedure CurPageChanged(PageID:Integer);
var Pick,Finished:Boolean;
begin
 if WizardSilent then Exit;
 Pick:=PageID=wpSelectDir;
 if Pick then begin PathBox.Text:=WizardForm.DirEdit.Text;Link:=WizardIsTaskSelected('desktopicon');end;
 Finished:=PageID=wpFinished;
 P.Visible:=Pick or Finished or (PageID=wpInstalling);
 if not P.Visible then Exit;
 P.BringToFront;
 Opts.Visible:=Pick;PathBox.Visible:=Pick;Choose.Visible:=Pick;
 OnBtn.Visible:=Pick and Link;OffBtn.Visible:=Pick and not Link;
 Go.Visible:=Pick;Cross.Visible:=Pick;
 Launch.Visible:=Finished and DockStopped;
 Done.Visible:=Finished and not Launch.Visible;
 Title.Visible:=not Pick;Info.Visible:=Finished;
 Bar.Visible:=PageID=wpInstalling;
 if Finished then begin
   Title.Caption:='安装完成';
   if Launch.Visible then Info.Caption:='WaverDock 已准备就绪。'
   else Info.Caption:='请先从托盘退出运行中的版本，再从开始菜单打开。';
 end;
end;
procedure CurInstallProgressChanged(CurProgress, MaxProgress: Integer);
begin
 if not WizardSilent and (MaxProgress>0) then Bar.Position:=Round(100.0*CurProgress/MaxProgress);
end;

