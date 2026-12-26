; Lama Setup Wizard (Inno Setup 6)
;
; Build from the repository root:
;   installer\scripts\build_windows.ps1 -Version 0.1.6-s4nsnf -Arch x64
; or directly:
;   ISCC.exe /DAppVersion=0.1.6-s4nsnf /DNumericVersion=0.1.6.0 /DTargetArch=x64 installer\windows\lama.iss
;
; The build script supplies AppVersion, NumericVersion, TargetArch, and
; SourceExe. The fallbacks below only keep the script parseable for checks.

#ifndef AppVersion
  #define AppVersion "0.0.0-dev"
#endif

#ifndef NumericVersion
  #define NumericVersion "0.0.0.0"
#endif

#ifndef TargetArch
  #define TargetArch "x64"
#endif

#ifndef SourceExe
  #define SourceExe "..\..\target\release\lama.exe"
#endif

[Setup]
AppId={{AC164D80-35E2-4F27-A3F1-8F9D7D1E4F30}
AppName=Lama
AppVersion={#AppVersion}
AppVerName=Lama {#AppVersion}
VersionInfoVersion={#NumericVersion}
AppPublisher=Lama
AppPublisherURL=https://github.com/lamalang/lamalang
AppSupportURL=https://lamalang.github.io/lamalang/
AppUpdatesURL=https://github.com/lamalang/lamalang/releases
DefaultDirName={autopf}\Lama
DefaultGroupName=Lama
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
LicenseFile=..\..\LICENSE
UninstallDisplayName=Lama
UninstallDisplayIcon={app}\bin\lama.exe
OutputDir=..\dist
OutputBaseFilename=lama-{#AppVersion}-windows-{#TargetArch}-setup
SetupIconFile=assets\lama.ico
WizardImageFile=assets\wizard-sidebar.bmp
WizardSmallImageFile=assets\wizard-header.bmp
#if TargetArch == "x86"
ArchitecturesAllowed=x86compatible
#else
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
#endif
ChangesEnvironment=yes
ChangesAssociations=yes
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ShowLanguageDialog=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Components]
Name: "core"; Description: "Lama Compiler & Runtime (required)"; Types: full compact custom; Flags: fixed
Name: "path"; Description: "Add Lama to PATH"; Types: full compact custom
Name: "assoc"; Description: "File associations (.lc and .llama)"; Types: full compact custom
Name: "shortcuts"; Description: "Documentation shortcut and Start Menu items"; Types: full compact custom
Name: "toolchain"; Description: "Check for a C/C++ compiler after installation"; Types: full compact custom
Name: "config"; Description: "Create default user configuration (~/.lama/config.toml) if missing"; Types: custom

[InstallDelete]
; Upgrade safety: managed directories are replaced so stale std/ files do not
; survive an upgrade. User files outside bin/ and std/ are kept.
Type: filesandordirs; Name: "{app}\bin"; Components: core
Type: filesandordirs; Name: "{app}\std"; Components: core
Type: filesandordirs; Name: "{app}\clib"; Components: core

[Files]
Source: "{#SourceExe}"; DestDir: "{app}\bin"; Flags: ignoreversion; Components: core
Source: "..\..\src\std\*"; DestDir: "{app}\std"; Flags: ignoreversion recursesubdirs createallsubdirs; Excludes: "*.o,*.obj,*.pyc,__pycache__"; Components: core
Source: "..\..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "assets\lama.ico"; DestDir: "{app}"; Flags: ignoreversion; Components: assoc

[Icons]
Name: "{group}\Documentation"; Filename: "https://lamalang.github.io/lamalang/"; Components: shortcuts
Name: "{group}\Uninstall Lama"; Filename: "{uninstallexe}"; Components: shortcuts

[Run]
Filename: "cmd.exe"; Parameters: "/K ""{app}\bin\lama.exe"" --version"; WorkingDir: "{app}"; Description: "Open a command prompt and verify with lama --version"; Flags: postinstall nowait skipifsilent unchecked
Filename: "https://lamalang.github.io/lamalang/"; Description: "Open the Lama documentation site"; Flags: postinstall shellexec nowait skipifsilent unchecked

[Registry]
; HKA resolves to HKLM for machine-wide installs and HKCU for per-user installs.
; File associations must live under Software\Classes, never at the root of
; HKA, HKLM, or HKCU (that fails with RegCreateKeyEx error 87).
Root: HKA; Subkey: "Software\Classes\.lc"; ValueType: string; ValueName: ""; ValueData: "Lama.Source"; Flags: uninsdeletevalue; Components: assoc
Root: HKA; Subkey: "Software\Classes\.llama"; ValueType: string; ValueName: ""; ValueData: "Lama.Source"; Flags: uninsdeletevalue; Components: assoc
Root: HKA; Subkey: "Software\Classes\Lama.Source"; ValueType: string; ValueName: ""; ValueData: "Lama source file"; Flags: uninsdeletekey; Components: assoc
Root: HKA; Subkey: "Software\Classes\Lama.Source\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\lama.ico"; Flags: uninsdeletekey; Components: assoc
Root: HKA; Subkey: "Software\Classes\Lama.Source\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\bin\lama.exe"" ""%1"""; Flags: uninsdeletekey; Components: assoc

[UninstallDelete]
Type: filesandordirs; Name: "{app}\std"
Type: filesandordirs; Name: "{app}\bin"
Type: filesandordirs; Name: "{app}\clib"

[Code]
const
  LAMA_HWND_BROADCAST = $FFFF;
  WM_SETTINGCHANGE = $001A;
  SMTO_ABORTIFHUNG = $0002;

function SendMessageTimeout(hWnd: Integer; Msg: Integer; wParam: Integer; lParam: String;
  fuFlags: Integer; uTimeout: Integer; var lpdwResult: Integer): Integer;
  external 'SendMessageTimeoutW@user32.dll stdcall';

var
  ClPath: String;
  GccPath: String;
  GppPath: String;
  ClangPath: String;
  ClangPpPath: String;

function SearchOnPath(const FileName: String): String;
var
  Remaining: String;
  Directory: String;
  Candidate: String;
  Separator: Integer;
begin
  Result := '';
  Remaining := GetEnv('PATH');
  while Remaining <> '' do
  begin
    Separator := Pos(';', Remaining);
    if Separator = 0 then
    begin
      Directory := Remaining;
      Remaining := '';
    end
    else
    begin
      Directory := Copy(Remaining, 1, Separator - 1);
      Delete(Remaining, 1, Separator);
    end;

    Directory := Trim(Directory);
    if (Length(Directory) >= 2) and (Directory[1] = '"') and
       (Directory[Length(Directory)] = '"') then
      Directory := Copy(Directory, 2, Length(Directory) - 2);
    if Directory <> '' then
    begin
      if Directory[Length(Directory)] = '\' then
        Candidate := Directory + FileName
      else
        Candidate := Directory + '\' + FileName;
      if FileExists(Candidate) then
      begin
        Result := Candidate;
        Exit;
      end;
    end;
  end;
end;

procedure DetectCompilers;
begin
  ClPath := SearchOnPath('cl.exe');
  GccPath := SearchOnPath('gcc.exe');
  GppPath := SearchOnPath('g++.exe');
  ClangPath := SearchOnPath('clang.exe');
  ClangPpPath := SearchOnPath('clang++.exe');
end;

function HasCompiler: Boolean;
begin
  DetectCompilers;
  Result := (ClPath <> '') or (GccPath <> '') or (GppPath <> '') or
    (ClangPath <> '') or (ClangPpPath <> '');
end;

function CompilerSetting: String;
begin
  DetectCompilers;
  if ClangPpPath <> '' then
    Result := ClangPpPath
  else if GppPath <> '' then
    Result := GppPath
  else if ClPath <> '' then
    Result := ClPath
  else if ClangPath <> '' then
    Result := ClangPath
  else if GccPath <> '' then
    Result := GccPath
  else
    Result := 'g++';
end;

function TomlEscape(const Value: String): String;
begin
  Result := Value;
  StringChangeEx(Result, '\', '\\', True);
  StringChangeEx(Result, '"', '\"', True);
end;

function ConfigContents: String;
begin
  Result :=
    'library_paths = []' + #13#10 +
    'default_backend = "cpp"' + #13#10 +
    'cxx_compiler = "' + TomlEscape(CompilerSetting) + '"' + #13#10 + #13#10 +
    '[dependencies.sqlite3]' + #13#10 +
    'name = "sqlite3"' + #13#10 +
    'version = "3.36.0"' + #13#10 +
    'url = "https://www.sqlite.org/2021/sqlite-amalgamation-3360000.zip"' + #13#10 +
    'description = "SQLite Embedded Database Engine C Amalgamation"' + #13#10 + #13#10 +
    '[dependencies.curl]' + #13#10 +
    'name = "curl"' + #13#10 +
    'version = "7.80.0"' + #13#10 +
    'url = "https://github.com/curl/curl/archive/refs/tags/curl-7_80_0.zip"' + #13#10 +
    'description = "Command line tool and library for transferring data with URLs"' + #13#10 + #13#10 +
    '[dependencies.zlib]' + #13#10 +
    'name = "zlib"' + #13#10 +
    'version = "1.2.11"' + #13#10 +
    'url = "https://github.com/madler/zlib/archive/refs/tags/v1.2.11.zip"' + #13#10 +
    'description = "Zlib Compression Library"' + #13#10 + #13#10 +
    '[dependencies.openssl]' + #13#10 +
    'name = "openssl"' + #13#10 +
    'version = "3.0.0"' + #13#10 +
    'url = "https://github.com/openssl/openssl/archive/refs/tags/openssl-3.0.0.zip"' + #13#10 +
    'description = "OpenSSL Cryptography and SSL/TLS Toolkit"' + #13#10;
end;

procedure InitializeUserConfig;
var
  ConfigPath: String;
  UserProfile: String;
begin
  UserProfile := GetEnv('USERPROFILE');
  if UserProfile = '' then
    RaiseException('Could not determine the current user profile directory.');
  ConfigPath := UserProfile + '\.lama\config.toml';
  if FileExists(ConfigPath) then
    Exit;
  if not ForceDirectories(ExtractFileDir(ConfigPath)) then
    RaiseException('Could not create the .lama configuration directory.');
  if FileExists(ConfigPath) then
    Exit;
  if not SaveStringToFile(ConfigPath, ConfigContents, False) then
    RaiseException('Could not write the Lama configuration file.');
end;

function IsPathEntry(const Candidate: String; const Entry: String): Boolean;
var
  Value: String;
begin
  Value := Trim(Candidate);
  if (Length(Value) >= 2) and (Value[1] = '"') and
     (Value[Length(Value)] = '"') then
    Value := Copy(Value, 2, Length(Value) - 2);
  while (Length(Value) > 3) and (Value[Length(Value)] = '\') do
    Value := Copy(Value, 1, Length(Value) - 1);
  Result := Lowercase(Value) = Lowercase(Entry);
end;

function PathContainsEntry(const ExistingPath: String; const Entry: String): Boolean;
var
  Remaining: String;
  Candidate: String;
  Separator: Integer;
begin
  Result := False;
  Remaining := ExistingPath;
  while Remaining <> '' do
  begin
    Separator := Pos(';', Remaining);
    if Separator = 0 then
    begin
      Candidate := Remaining;
      Remaining := '';
    end
    else
    begin
      Candidate := Copy(Remaining, 1, Separator - 1);
      Delete(Remaining, 1, Separator);
    end;
    if IsPathEntry(Candidate, Entry) then
    begin
      Result := True;
      Exit;
    end;
  end;
end;

procedure BroadcastEnvironmentChange;
var
  MsgResult: Integer;
begin
  SendMessageTimeout(LAMA_HWND_BROADCAST, WM_SETTINGCHANGE, 0, 'Environment',
    SMTO_ABORTIFHUNG, 5000, MsgResult);
end;

procedure AddLamaToPath;
var
  ExistingPath: String;
  BinPath: String;
  SubKey: String;
  RootKey: Integer;
begin
  BinPath := ExpandConstant('{app}\bin');
  if IsAdminInstallMode then
  begin
    RootKey := HKLM;
    SubKey := 'SYSTEM\CurrentControlSet\Control\Session Manager\Environment';
  end
  else
  begin
    RootKey := HKCU;
    SubKey := 'Environment';
  end;
  if not RegQueryStringValue(RootKey, SubKey, 'Path', ExistingPath) then
    ExistingPath := '';
  if not PathContainsEntry(ExistingPath, BinPath) then
  begin
    if ExistingPath = '' then
      ExistingPath := BinPath
    else
      ExistingPath := BinPath + ';' + ExistingPath;
    RegWriteStringValue(RootKey, SubKey, 'Path', ExistingPath);
    BroadcastEnvironmentChange;
  end;
end;

procedure RemovePathEntry(const RootKey: Integer; const SubKey: String; const BinPath: String);
var
  ExistingPath: String;
  Remaining: String;
  Candidate: String;
  UpdatedPath: String;
  Separator: Integer;
begin
  if not RegQueryStringValue(RootKey, SubKey, 'Path', ExistingPath) then
    Exit;
  if not PathContainsEntry(ExistingPath, BinPath) then
    Exit;
  Remaining := ExistingPath;
  UpdatedPath := '';
  while Remaining <> '' do
  begin
    Separator := Pos(';', Remaining);
    if Separator = 0 then
    begin
      Candidate := Remaining;
      Remaining := '';
    end
    else
    begin
      Candidate := Copy(Remaining, 1, Separator - 1);
      Delete(Remaining, 1, Separator);
    end;
    if (Trim(Candidate) <> '') and not IsPathEntry(Candidate, BinPath) then
    begin
      if UpdatedPath <> '' then
        UpdatedPath := UpdatedPath + ';';
      UpdatedPath := UpdatedPath + Candidate;
    end;
  end;
  RegWriteStringValue(RootKey, SubKey, 'Path', UpdatedPath);
end;

procedure RemoveLamaFromPath;
var
  BinPath: String;
begin
  BinPath := ExpandConstant('{app}\bin');
  RemovePathEntry(HKCU, 'Environment', BinPath);
  try
    RemovePathEntry(HKLM, 'SYSTEM\CurrentControlSet\Control\Session Manager\Environment', BinPath);
  except
  end;
  BroadcastEnvironmentChange;
end;

procedure CheckToolchain;
begin
  if not HasCompiler then
    MsgBox(
      'Lama was installed, but no C/C++ compiler was found on PATH.' + #13#10#13#10 +
      'Lama compiles programs with a C/C++ toolchain. Install one of these, ' +
      'then open a new terminal:' + #13#10 +
      '  - Visual Studio Build Tools with the "Desktop development with C++" workload (cl.exe)' + #13#10 +
      '  - MSYS2 / MinGW-w64 (gcc/g++)' + #13#10 +
      '  - LLVM (clang/clang++)' + #13#10#13#10 +
      'Documentation: https://lamalang.github.io/lamalang/',
      mbInformation, MB_OK);
end;

procedure InitializeWizard;
begin
  WizardForm.WelcomeLabel1.Caption := 'Welcome to the Lama Setup Wizard';
  WizardForm.WelcomeLabel2.Caption :=
    'This wizard will install Lama {#AppVersion} on your computer.' + #13#10#13#10 +
    'Lama is a simple, fast programming language with a native C++ backend.' + #13#10#13#10 +
    'Click Next to continue, or Cancel to exit Setup.';
  WizardForm.WelcomeLabel2.Height := ScaleY(96);
  DetectCompilers;
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
  begin
    SaveStringToFile(ExpandConstant('{app}\VERSION'), '{#AppVersion}' + #13#10, False);
    if WizardIsComponentSelected('path') then
      AddLamaToPath;
    if WizardIsComponentSelected('config') then
      InitializeUserConfig;
    if WizardIsComponentSelected('toolchain') then
      CheckToolchain;
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
    RemoveLamaFromPath;
end;
