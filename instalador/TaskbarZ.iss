; Instalador do Taskbar Z (Inno Setup 6). Gerado pelo empacotar.ps1 e pelo GitHub Actions:
;   ISCC.exe /DVersao=0.3.0-beta /DVersaoNum=0.3.0.0 instalador\TaskbarZ.iss
; Por usuario, sem administrador, em %LocalAppData%\Programs\TaskbarZ (a mesma pasta do instalador
; antigo, entao atualiza por cima dele). Atualizacao automatica: /VERYSILENT (ou o --silencioso
; dos atualizadores antigos, que este instalador converte).

#ifndef Versao
  #define Versao "0.0.0-dev"
#endif
#ifndef VersaoNum
  #define VersaoNum "0.0.0.0"
#endif

[Setup]
AppId={{6F2B1C3E-8A4D-4E5F-9B7C-2D1E0F3A4B5C}
AppName=Taskbar Z
AppVersion={#Versao}
AppVerName=Taskbar Z {#Versao}
AppPublisher=Taskbar Z (open source)
AppPublisherURL=https://github.com/asguth/taskbar-z
AppSupportURL=https://github.com/asguth/taskbar-z/issues
AppUpdatesURL=https://github.com/asguth/taskbar-z/releases
AppCopyright=GPL-3.0-or-later
VersionInfoVersion={#VersaoNum}
VersionInfoProductName=Taskbar Z
VersionInfoDescription=Taskbar Z Setup
VersionInfoCompany=Taskbar Z (open source)
VersionInfoCopyright=GPL-3.0-or-later
DefaultDirName={localappdata}\Programs\TaskbarZ
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
PrivilegesRequired=lowest
OutputDir=..\dist
OutputBaseFilename=TaskbarZ-Setup-{#Versao}
SetupIconFile=..\assets\TaskbarZ.ico
UninstallDisplayIcon={app}\TaskbarZ.exe
UninstallDisplayName=Taskbar Z
; Sem compressao: conteudo muito comprimido parece "empacotado/ofuscado" para a heuristica de
; alguns antivirus (Skyhigh acusava ObfuscatedPoly com lzma2/ultra). Custa poucos MB.
Compression=none
SolidCompression=no
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; Windows 11 (build 22000) ou mais novo.
MinVersion=10.0.22000
CloseApplications=no
RestartApplications=no
ShowLanguageDialog=no
LanguageDetectionMethod=uilanguage

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "ptbr"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"

[CustomMessages]
en.AbrirApp=Open Taskbar Z
ptbr.AbrirApp=Abrir o Taskbar Z
es.AbrirApp=Abrir Taskbar Z

[Files]
Source: "..\target\release\TaskbarZ.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\release\taskbarz_explorer.dll"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\Taskbar Z"; Filename: "{app}\TaskbarZ.exe"

[Registry]
; Abre com o Windows so numa instalacao nova: numa atualizacao, respeita o que o usuario escolheu.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "TaskbarZ"; ValueData: """{app}\TaskbarZ.exe"""; Flags: uninsdeletevalue; Check: InstalacaoNova

[Run]
; Silencioso (atualizacao automatica): abre sozinho. Com o assistente: caixa marcada no fim.
Filename: "{app}\TaskbarZ.exe"; Flags: nowait; Check: WizardSilent
Filename: "{app}\TaskbarZ.exe"; Description: "{cm:AbrirApp}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
; Fecha o Taskbar Z, devolve a barra do Windows e o cursor, tira o servico e a inicializacao.
Filename: "{app}\TaskbarZ.exe"; Parameters: "--antes-de-desinstalar"; Flags: waituntilterminated runhidden; RunOnceId: "TaskbarZAntes"

[UninstallDelete]
Type: filesandordirs; Name: "{app}"

[Code]
var
  Nova: Boolean;

function InstalacaoNova(): Boolean;
begin
  Result := Nova;
end;

// Atualizadores antigos (0.1 a 0.2.1) chamam o instalador com --silencioso: reabre em modo
// silencioso de verdade e encerra esta copia.
function InitializeSetup(): Boolean;
var
  i, Codigo: Integer;
begin
  Result := True;
  for i := 1 to ParamCount do
    if CompareText(ParamStr(i), '--silencioso') = 0 then
    begin
      Exec(ExpandConstant('{srcexe}'), '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP-', '', SW_HIDE, ewNoWait, Codigo);
      Result := False;
      Exit;
    end;
  Nova := not FileExists(ExpandConstant('{localappdata}\Programs\TaskbarZ\TaskbarZ.exe'));
end;

// Apaga restos de atualizacoes anteriores (exes renomeados que ja nao estao em uso).
procedure LimparAntigos(Pasta: String);
var
  F: TFindRec;
begin
  if FindFirst(Pasta + '\*.old-*', F) then
  try
    repeat
      DeleteFile(Pasta + '\' + F.Name);
    until not FindNext(F);
  finally
    FindClose(F);
  end;
end;

// Antes de copiar: fecha o Taskbar Z (ele devolve a barra do Windows) e tira o exe do caminho.
// O servico roda o mesmo exe e o mantem aberto; renomear um exe em uso e permitido.
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Exe: String;
  Codigo, i: Integer;
begin
  Result := '';
  Exe := ExpandConstant('{app}\TaskbarZ.exe');
  if FileExists(Exe) then
  begin
    Exec(Exe, '--sair', '', SW_HIDE, ewWaitUntilTerminated, Codigo);
    i := 0;
    while (FindWindowByClassName('TaskbarZ.Principal') <> 0) and (i < 80) do
    begin
      Sleep(100);
      i := i + 1;
    end;
    Sleep(300);
    LimparAntigos(ExpandConstant('{app}'));
    if not DeleteFile(Exe) then
      RenameFile(Exe, Exe + '.old-' + GetDateTimeString('yyyymmddhhnnss', #0, #0));
  end;
  // Entrada de "Aplicativos instalados" do instalador antigo (o Inno cria a dele).
  RegDeleteKeyIncludingSubkeys(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Uninstall\TaskbarZ');
end;

// Depois de instalar: tira o aviso de "saida intencional" que o --sair deixa para o servico,
// para ele reabrir a versao nova.
procedure CurStepChanged(CurStep: TSetupStep);
var
  F: TFindRec;
  Pasta: String;
begin
  if CurStep = ssPostInstall then
  begin
    Pasta := ExpandConstant('{commonappdata}\TaskbarZ');
    if FindFirst(Pasta + '\quit-*.flag', F) then
    try
      repeat
        DeleteFile(Pasta + '\' + F.Name);
      until not FindNext(F);
    finally
      FindClose(F);
    end;
  end;
end;
