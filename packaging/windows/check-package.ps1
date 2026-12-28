# Install with the installer, unpack the portable zip, and check that each copy opens its window on this PC and
# keeps its data where it should.
param(
    [Parameter(Mandatory)] [string] $Installer,
    [Parameter(Mandatory)] [string] $Portable,
    [Parameter(Mandatory)] [ValidateSet('x86_64', 'arm64')] [string] $Arch
)
$ErrorActionPreference = 'Stop'

function Assert($Condition, $Message) {
    if (-not $Condition) {
        Write-Output "::error::$Message ($Arch)"
        exit 1
    }
}

function Test-Window($Exe) {
    $app = Start-Process $Exe -PassThru
    $open = $false
    foreach ($i in 1..30) {
        Start-Sleep 1
        $app.Refresh()
        if ($app.HasExited) { break }
        if ($app.MainWindowHandle -ne 0) { $open = $true; break }
    }
    Assert $open "$Exe showed no window; exited: $($app.HasExited)"
    Start-Sleep 5
    $app.Refresh()
    Assert (-not $app.HasExited) "$Exe closed right after opening its window"
    Stop-Process -Id $app.Id -Force
    $app.WaitForExit()
    Write-Output "$Exe opened its window"
}

$profileData = Join-Path $env:APPDATA 'rustomnia'
if (Test-Path $profileData) { Remove-Item $profileData -Recurse -Force }

# Portable first, so that the profile folder can only come from the installed copy.
$folder = Join-Path $env:RUNNER_TEMP 'portable'
Expand-Archive $Portable $folder
$exe = (Get-ChildItem $folder -Recurse -Filter rustomnia.exe).FullName
python packaging/windows/check-exe.py $exe $Arch
Assert ($LASTEXITCODE -eq 0) 'the portable program failed its checks'
Test-Window $exe
Assert (Test-Path (Join-Path (Split-Path $exe) 'data')) 'the portable copy made no data folder beside itself'
Assert (-not (Test-Path $profileData)) 'the portable copy wrote to the user profile'

$setup = Start-Process $Installer -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/CURRENTUSER' -Wait -PassThru
Assert ($setup.ExitCode -eq 0) "the installer ended with code $($setup.ExitCode)"
$installed = Join-Path $env:LOCALAPPDATA 'Programs\rustomnia'
python packaging/windows/check-exe.py (Join-Path $installed 'rustomnia.exe') $Arch
Assert ($LASTEXITCODE -eq 0) 'the installed program failed its checks'
$shortcut = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\rustomnia.lnk'
Assert (Test-Path $shortcut) 'the installer made no Start menu shortcut'
Test-Window (Join-Path $installed 'rustomnia.exe')
Assert (Test-Path $profileData) 'the installed copy made no data folder in the user profile'

$remove = Start-Process (Join-Path $installed 'unins000.exe') -ArgumentList '/VERYSILENT', '/NORESTART' -Wait -PassThru
Assert ($remove.ExitCode -eq 0) 'the uninstaller failed'
Start-Sleep 5
Assert (-not (Test-Path (Join-Path $installed 'rustomnia.exe'))) 'the uninstaller left the program behind'
Write-Output 'installed, started and uninstalled'
