; Instalador do FinLauncher (Inno Setup 6), gerado por ferramentas\empacotar.ps1.
;
; Instala só para o usuário atual, sem pedir administrador, e escolhe sozinho entre 64 e 32 bits.
; Se faltar o Windows App Runtime, baixa o instalador oficial da Microsoft.

#ifndef Versao
  #error Defina a versão: /DVersao=1.2.3
#endif
#ifndef Pacotes
  #error Defina a pasta dos executáveis: /DPacotes=C:\...\target\pacotes
#endif

[Setup]
AppId={{6C0B2B0E-5D0B-4B43-9C39-2B5E8F2E7A41}
AppName=FinLauncher
AppVersion={#Versao}
AppPublisher=SharkSource
AppPublisherURL=https://github.com/SharkSource/FinLauncher
AppSupportURL=https://github.com/SharkSource/FinLauncher/issues
VersionInfoVersion={#Versao}
DefaultDirName={localappdata}\Programs\FinLauncher
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
MinVersion=10.0.17763
ArchitecturesInstallIn64BitMode=x64compatible
; Quem fecha o programa é EncerrarPrograma: o residente não tem janela para o Windows fechar.
CloseApplications=no
OutputDir={#Pacotes}
OutputBaseFilename=finlauncher-{#Versao}-instalador
SetupIconFile=..\assets\finlauncher.ico
UninstallDisplayIcon={app}\finlauncher.exe
UninstallDisplayName=FinLauncher
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes

[Languages]
Name: "ptbr"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[Tasks]
Name: "iniciar"; Description: "Iniciar com o Windows, para o atalho da busca estar sempre pronto"
Name: "area"; Description: "Criar um atalho na área de trabalho"; Flags: unchecked

[Files]
Source: "{#Pacotes}\x64\finlauncher.exe"; DestDir: "{app}"; Check: EmX64; Flags: ignoreversion
Source: "{#Pacotes}\x86\finlauncher.exe"; DestDir: "{app}"; Check: not EmX64; Flags: ignoreversion
Source: "{#Pacotes}\LICENCAS-DE-TERCEIROS.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\FinLauncher"; Filename: "{app}\finlauncher.exe"
Name: "{userdesktop}\FinLauncher"; Filename: "{app}\finlauncher.exe"; Tasks: area

[Registry]
; O mesmo valor que a opção dos Ajustes grava. A segunda linha só garante a remoção, caso a opção
; tenha sido ligada depois, por lá.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "FinLauncher"; ValueData: """{app}\finlauncher.exe"" --bandeja"; Tasks: iniciar
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "FinLauncher"; Flags: uninsdeletevalue dontcreatekey

[Run]
Filename: "{app}\finlauncher.exe"; Description: "Abrir o FinLauncher"; Flags: nowait postinstall skipifsilent

[Code]
const
  PacotesDoWindows = 'Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages';
  PaginaDoRuntime = 'https://learn.microsoft.com/windows/apps/windows-app-sdk/downloads';
  VersaoMinima = '2.6.4.0';

var
  PaginaDeDownload: TDownloadWizardPage;

function EmX64: Boolean;
begin
  Result := IsX64Compatible;
end;

function Arquitetura: String;
begin
  if EmX64 then
    Result := 'x64'
  else
    Result := 'x86';
end;

{ Os pacotes aparecem como Microsoft.WindowsAppRuntime.2_2.7.2.0_x64__8wekyb3d8bbwe. }
function RuntimeInstalado: Boolean;
var
  Nomes: TArrayOfString;
  Prefixo, Resto: String;
  I, Fim: Integer;
  Encontrada, Minima: Int64;
begin
  Result := False;
  Prefixo := 'Microsoft.WindowsAppRuntime.2_';
  if not StrToVersion(VersaoMinima, Minima) then
    Exit;
  if not RegGetSubkeyNames(HKCU, PacotesDoWindows, Nomes) then
    Exit;
  for I := 0 to GetArrayLength(Nomes) - 1 do
  begin
    if CompareText(Copy(Nomes[I], 1, Length(Prefixo)), Prefixo) <> 0 then
      Continue;
    Resto := Copy(Nomes[I], Length(Prefixo) + 1, Length(Nomes[I]));
    Fim := Pos('_', Resto);
    if (Fim > 0)
      and (CompareText(Copy(Resto, Fim, 6), '_' + Arquitetura + '__') = 0)
      and StrToVersion(Copy(Resto, 1, Fim - 1), Encontrada)
      and (ComparePackedVersion(Encontrada, Minima) >= 0) then
    begin
      Result := True;
      Exit;
    end;
  end;
end;

{ O residente e as janelas são processos deste usuário; não há nada por salvar neles. }
procedure EncerrarPrograma;
var
  Codigo: Integer;
begin
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM finlauncher.exe', '', SW_HIDE, ewWaitUntilTerminated, Codigo);
end;

procedure InitializeWizard;
begin
  PaginaDeDownload := CreateDownloadPage('Windows App Runtime', 'Baixando da Microsoft um componente de que o FinLauncher precisa (cerca de 120 MB).', nil);
end;

function InstalarRuntime: String;
var
  Codigo: Integer;
begin
  Result := '';
  PaginaDeDownload.Clear;
  PaginaDeDownload.Add('https://aka.ms/windowsappsdk/2.7/latest/windowsappruntimeinstall-' + Arquitetura + '.exe', 'windowsappruntimeinstall.exe', '');
  PaginaDeDownload.Show;
  try
    try
      PaginaDeDownload.Download;
    except
      Result := 'Não foi possível baixar o Windows App Runtime: ' + GetExceptionMessage;
    end;
  finally
    PaginaDeDownload.Hide;
  end;
  if Result <> '' then
    Exit;
  if not ShellExec('', ExpandConstant('{tmp}\windowsappruntimeinstall.exe'), '--quiet', '', SW_HIDE, ewWaitUntilTerminated, Codigo) then
    Result := 'Não foi possível instalar o Windows App Runtime: ' + SysErrorMessage(Codigo)
  else if not RuntimeInstalado then
    Result := 'A instalação do Windows App Runtime não foi concluída (código ' + IntToStr(Codigo) + ').';
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  if not RuntimeInstalado then
    Result := InstalarRuntime;
  if Result <> '' then
    Result := Result + #13#10#13#10 + 'Instale-o por ' + PaginaDoRuntime + ' e abra este instalador de novo.'
  else
    EncerrarPrograma;
end;

procedure CurUninstallStepChanged(Etapa: TUninstallStep);
var
  Dados: String;
begin
  if Etapa = usUninstall then
    EncerrarPrograma;
  if Etapa = usPostUninstall then
  begin
    Dados := ExpandConstant('{localappdata}\FinLauncher');
    if DirExists(Dados) and (SuppressibleMsgBox('Apagar também os favoritos, as categorias e as preferências do FinLauncher?', mbConfirmation, MB_YESNO or MB_DEFBUTTON2, IDNO) = IDYES) then
      DelTree(Dados, True, True, True);
  end;
end;
