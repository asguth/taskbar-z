﻿; Instalador do Taskbar Z (Inno Setup 6.7.4 ou mais novo), no mesmo modelo do instalador do Arke:
; assistente moderno que segue o tema claro/escuro do Windows, por usuario (sem administrador).
;
;   iscc /DAppVersion=0.3.0-beta /DSourceExe=..\target\release\TaskbarZ.exe /O..\dist installer\taskbarz.iss
;
; O empacotar.ps1 faz isso. Instala em %LocalAppData%\Programs\TaskbarZ (a pasta que o atualizador
; do app reconhece como "instalado"), cria o atalho no Menu Iniciar, a entrada em Configuracoes >
; Aplicativos e, so na primeira instalacao, a abertura com o Windows (HKCU\...\Run).
;
; Atualizacao automatica: o Taskbar Z roda o setup novo com
;   /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /LAUNCH
; e /LAUNCH abre a versao nova no fim. Versoes ate a 0.2.3-beta chamam o setup com --silencioso:
; o setup se reabre sozinho com as opcoes acima (InitializeSetup).
;
; Desinstalar roda `TaskbarZ.exe --antes-de-desinstalar` (fecha o shell, devolve a barra do
; Windows e o cursor, tira o servico e a inicializacao) e pergunta se guarda as configuracoes.

#if Ver < EncodeVer(6,7,4)
  #error E preciso o Inno Setup 6.7.4 ou mais novo
#endif

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef SourceExe
  #error Passe /DSourceExe=<caminho do TaskbarZ.exe>
#endif
; So para previas: /DWizardMode=light ou dark; as releases seguem o Windows (dynamic).
#ifndef WizardMode
  #define WizardMode "dynamic"
#endif

[Setup]
AppId={{BB84C634-E21D-4E67-A220-DD6F1B37C256}
AppName=Taskbar Z
AppVersion={#AppVersion}
AppVerName=Taskbar Z {#AppVersion}
AppPublisher=Taskbar Z
AppPublisherURL=https://github.com/asguth/taskbar-z
AppSupportURL=https://github.com/asguth/taskbar-z/issues
AppUpdatesURL=https://github.com/asguth/taskbar-z/releases
VersionInfoVersion={#Copy(AppVersion, 1, Pos("-", AppVersion + "-") - 1)}
VersionInfoProductName=Taskbar Z
VersionInfoDescription=Taskbar Z setup
; Por usuario e sempre na mesma pasta: o atualizador do app procura o exe la.
DefaultDirName={autopf}\TaskbarZ
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.22000
OutputBaseFilename=TaskbarZ-Setup-{#AppVersion}
SetupIconFile=..\assets\TaskbarZ.ico
UninstallDisplayIcon={app}\TaskbarZ.exe
UninstallDisplayName=Taskbar Z
WizardStyle=modern {#WizardMode}
WizardSizePercent=100
WizardImageFile=wizard-100.bmp,wizard-125.bmp,wizard-150.bmp,wizard-175.bmp,wizard-200.bmp
WizardSmallImageFile=wizard-small-100.bmp,wizard-small-125.bmp,wizard-small-150.bmp,wizard-small-175.bmp,wizard-small-200.bmp
; As imagens sao transparentes: servem no fundo claro e no escuro.
WizardImageFileDynamicDark=wizard-100.bmp,wizard-125.bmp,wizard-150.bmp,wizard-175.bmp,wizard-200.bmp
WizardSmallImageFileDynamicDark=wizard-small-100.bmp,wizard-small-125.bmp,wizard-small-150.bmp,wizard-small-175.bmp,wizard-small-200.bmp
WizardImageAlphaFormat=defined
WizardImageStretch=no
WizardImageBackColor=$fbfbfb
WizardImageBackColorDynamicDark=$272727
Compression=lzma2/max
SolidCompression=yes
; O Taskbar Z sai antes pelo caminho normal (PrepareToInstall); o resto o Windows fecha.
CloseApplications=force
CloseApplicationsFilter=TaskbarZ.exe
RestartApplications=no

[Languages]
Name: "ptbr"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"

[Messages]
; Sem a pagina "Pronto para instalar": o botao da pagina de tarefas ja instala.
ptbr.SelectTasksLabel2=Selecione as tarefas adicionais que o Assistente deve executar ao instalar o [name] e clique em Instalar.
en.SelectTasksLabel2=Select the additional tasks you would like Setup to perform while installing [name], then click Install.
es.SelectTasksLabel2=Seleccione las tareas adicionales que desea que se ejecuten al instalar [name] y haga clic en Instalar.

[CustomMessages]
ptbr.KeepSettings=Guardar as configurações, os apps fixados e o backup do Taskbar Z para a próxima vez?
en.KeepSettings=Keep your Taskbar Z settings, pinned apps and backup for next time?
es.KeepSettings=¿Guardar la configuración, las apps ancladas y la copia de seguridad de Taskbar Z para la próxima vez?
ptbr.Arke=Quer também um Explorador de Arquivos moderno? Conheça o Arke (github.com/Koimsurai/Arke)
en.Arke=Want a modern File Explorer too? Check out Arke (github.com/Koimsurai/Arke)
es.Arke=¿Quieres también un Explorador de archivos moderno? Conoce Arke (github.com/Koimsurai/Arke)

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[InstallDelete]
; Restos das versoes com o tema do Explorer (removido) e de exes trocados com o app aberto.
Type: files; Name: "{app}\taskbarz_explorer.dll"
Type: files; Name: "{app}\*.old-*"
Type: filesandordirs; Name: "{localappdata}\TaskbarZ\tap"
; O --sair deixa um aviso para o servico nao reabrir; a versao nova abre agora.
Type: files; Name: "{commonappdata}\TaskbarZ\quit-*.flag"

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "TaskbarZ.exe"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Taskbar Z"; Filename: "{app}\TaskbarZ.exe"; WorkingDir: "{app}"; Comment: "Barra de menus e dock em Liquid Glass"
Name: "{autodesktop}\Taskbar Z"; Filename: "{app}\TaskbarZ.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Registry]
; A entrada de desinstalacao do instalador antigo (Rust): agora quem aparece em Aplicativos e esta.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Uninstall\TaskbarZ"; Flags: deletekey
; Abre com o Windows so na primeira instalacao (quem desligou em Preferencias continua desligado).
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "TaskbarZ"; ValueData: """{app}\TaskbarZ.exe"""; Flags: uninsdeletevalue; Check: InstalacaoNova

[Run]
Filename: "{app}\TaskbarZ.exe"; Description: "{cm:LaunchProgram,Taskbar Z}"; Flags: nowait postinstall skipifsilent runasoriginaluser
Filename: "https://github.com/Koimsurai/Arke"; Description: "{cm:Arke}"; Flags: shellexec nowait postinstall skipifsilent unchecked runasoriginaluser
; Atualizacao silenciosa: o atualizador pede /LAUNCH para abrir a versao nova no fim.
Filename: "{app}\TaskbarZ.exe"; Check: AbrirDepoisDeAtualizar; Flags: nowait runasoriginaluser

[Code]
var
  Nova: Boolean;
  GuardarConfig: Boolean;

function TemParam(Nome: String): Boolean;
begin
  Result := Pos(Uppercase(Nome), Uppercase(GetCmdTail)) > 0;
end;

{ Versoes ate a 0.2.3-beta rodam o setup com --silencioso: reabre com as opcoes do Inno. }
function InitializeSetup: Boolean;
var
  Code: Integer;
begin
  Result := True;
  if TemParam('--silencioso') and not WizardSilent then
  begin
    Exec(ExpandConstant('{srcexe}'), '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /LAUNCH', '', SW_HIDE, ewNoWait, Code);
    Result := False;
  end;
end;

function InstalacaoNova: Boolean;
begin
  Result := Nova;
end;

function AbrirDepoisDeAtualizar: Boolean;
begin
  Result := WizardSilent and TemParam('/LAUNCH');
end;

{ Sem a pagina "Pronto", o botao da pagina de tarefas e o que instala: diz isso. }
procedure CurPageChanged(CurPageID: Integer);
begin
  if CurPageID = wpSelectTasks then
    WizardForm.NextButton.Caption := SetupMessage(msgButtonInstall);
end;

{ Pede para o Taskbar Z aberto sair (ele devolve a barra do Windows) e espera ate 8 s. Se o exe
  continuar preso (o servico roda o mesmo exe), renomeia: o Windows deixa renomear um exe em uso,
  e a versao nova entra com o nome certo. O renomeado e apagado na proxima atualizacao. }
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Exe: String;
  Code, I: Integer;
begin
  Result := '';
  Exe := ExpandConstant('{app}\TaskbarZ.exe');
  Nova := not FileExists(Exe);
  if Nova then
    Exit;
  Exec(Exe, '--sair', '', SW_HIDE, ewWaitUntilTerminated, Code);
  for I := 1 to 80 do
  begin
    if FindWindowByClassName('TaskbarZ.Principal') = 0 then
      Break;
    Sleep(100);
  end;
  Sleep(300);
  if not DeleteFile(Exe) then
    RenameFile(Exe, Exe + '.old-' + GetDateTimeString('yyyymmddhhnnss', #0, #0));
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Code, I: Integer;
  Exe: String;
begin
  if CurUninstallStep = usUninstall then
  begin
    if UninstallSilent then
      GuardarConfig := True
    else
      GuardarConfig := MsgBox(CustomMessage('KeepSettings'), mbConfirmation, MB_YESNO) = IDYES;
    Exe := ExpandConstant('{app}\TaskbarZ.exe');
    Exec(Exe, '--antes-de-desinstalar', '', SW_HIDE, ewWaitUntilTerminated, Code);
    { O Taskbar Z saiu, mas o Windows pode segurar o exe mais um pouco. }
    for I := 1 to 30 do
    begin
      if not FileExists(Exe) then
        Break;
      if DeleteFile(Exe) then
        Break;
      Sleep(500);
    end;
  end;
  if CurUninstallStep = usPostUninstall then
  begin
    DelTree(ExpandConstant('{localappdata}\TaskbarZ'), True, True, True);
    if not GuardarConfig then
      DelTree(ExpandConstant('{userappdata}\TaskbarZ'), True, True, True);
    DelTree(ExpandConstant('{app}'), True, True, True);
  end;
end;
