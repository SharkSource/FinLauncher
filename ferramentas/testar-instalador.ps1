# Instala, abre e desinstala o FinLauncher de verdade, conferindo cada etapa.
#
# Feito para uma máquina descartável: no fim, o programa fica desinstalado.

param([Parameter(Mandatory)] [string] $Pacotes)

$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'Este teste desinstala o FinLauncher. Para rodá-lo mesmo assim, defina CI=true.' }

$app = "$env:LOCALAPPDATA\Programs\FinLauncher"
$dados = "$env:LOCALAPPDATA\FinLauncher"
$executavel = "$app\finlauncher.exe"
$atalho = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\FinLauncher.lnk"
$silencioso = '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART'

function Conferir([string] $oque, $resultado) {
    if (-not $resultado) { throw "FALHOU: $oque" }
    Write-Host "ok: $oque"
}

function Esperar([int] $segundos, [scriptblock] $condicao) {
    $relogio = [Diagnostics.Stopwatch]::StartNew()
    while ($relogio.Elapsed.TotalSeconds -lt $segundos) {
        if (& $condicao) { return $true }
        Start-Sleep -Milliseconds 100
    }
    $false
}

function InicioAutomatico {
    (Get-Item 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run').GetValue('FinLauncher')
}

function Runtime {
    Get-ChildItem 'HKCU:\Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages' -ErrorAction SilentlyContinue |
        Where-Object PSChildName -like 'Microsoft.WindowsAppRuntime.2_*_x64__*' | ForEach-Object PSChildName
}

$instalador = (Get-Item "$Pacotes\finlauncher-*-instalador.exe").FullName
$zip = (Get-Item "$Pacotes\finlauncher-*-x64.zip").FullName
$temporaria = Join-Path ([IO.Path]::GetTempPath()) "finlauncher-teste-$PID"
Expand-Archive $zip $temporaria
Write-Host "Windows App Runtime antes: $((Runtime) ?? 'ausente')"

$registro = "$temporaria\instalacao.log"
$processo = Start-Process $instalador -ArgumentList ($silencioso + '/TASKS=iniciar' + "/LOG=`"$registro`"") -PassThru -Wait
if ($processo.ExitCode) { Get-Content $registro | Select-Object -Last 40 }
Conferir "instalação terminou com código $($processo.ExitCode)" ($processo.ExitCode -eq 0)
Conferir 'o executável é o de 64 bits do pacote' ((Get-FileHash $executavel).Hash -eq (Get-FileHash "$temporaria\finlauncher.exe").Hash)
Conferir 'licenças instaladas' ((Test-Path "$app\LICENSE.md") -and (Test-Path "$app\LICENCAS-DE-TERCEIROS.txt"))
Conferir 'atalho no Menu Iniciar' (Test-Path $atalho)
Conferir 'início com o Windows' ((InicioAutomatico) -eq "`"$executavel`" --bandeja")
Conferir "Windows App Runtime: $(Runtime)" (Runtime)

# A janela só aparece se o executável encontrar o runtime.
$env:FINLAUNCHER_DADOS = "$temporaria\dados"
$janela = Start-Process $executavel -ArgumentList '--ui=biblioteca' -PassThru
$env:FINLAUNCHER_DADOS = $null
$apareceu = Esperar 60 { $janela.Refresh(); $janela.HasExited -or $janela.MainWindowHandle -ne 0 }
Conferir 'a biblioteca abriu' ($apareceu -and -not $janela.HasExited)

# Continua aberta de propósito: o desinstalador precisa fechá-la.
$criada = -not (Test-Path $dados)
New-Item -ItemType Directory -Force $dados | Out-Null
$antes = @(Get-ChildItem $dados -Recurse -File).Count
$processo = Start-Process "$app\unins000.exe" -ArgumentList $silencioso -PassThru -Wait
Conferir "desinstalação terminou com código $($processo.ExitCode)" ($processo.ExitCode -eq 0)
Conferir 'o programa foi fechado e removido' (Esperar 30 { $janela.HasExited -and -not (Test-Path $executavel) })
Conferir 'atalho removido' (Esperar 10 { -not (Test-Path $atalho) })
Conferir 'início com o Windows removido' (-not (InicioAutomatico))
Conferir 'as preferências ficaram' ((Test-Path $dados) -and @(Get-ChildItem $dados -Recurse -File).Count -eq $antes)

if ($criada) { Remove-Item $dados -Recurse -Force }
Remove-Item $temporaria -Recurse -Force
Write-Host 'instalador aprovado'
