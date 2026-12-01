# Builds MatrixRain.scr with the C# compiler that ships in Windows and selects it for the current user.
param([int]$IdleSeconds = 600)
$ErrorActionPreference = 'Stop'
$source = Split-Path -Parent $MyInvocation.MyCommand.Path
$target = Join-Path $env:LOCALAPPDATA 'MatrixRain'
$csc = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
if (-not (Test-Path $csc)) { $csc = Join-Path $env:WINDIR 'Microsoft.NET\Framework\v4.0.30319\csc.exe' }
New-Item -ItemType Directory -Force $target | Out-Null

Get-Process SaverHotkey -ErrorAction SilentlyContinue | Stop-Process -Force
$references = '/r:System.dll', '/r:System.Drawing.dll', '/r:System.Windows.Forms.dll'
& $csc /nologo /optimize+ /target:winexe /platform:anycpu $references "/out:$target\MatrixRain.scr" "$source\MatrixRain.cs"
if ($LASTEXITCODE) { throw 'MatrixRain.scr did not compile' }
& $csc /nologo /optimize+ /target:winexe $references "/out:$target\SaverHotkey.exe" "$source\SaverHotkey.cs"
if ($LASTEXITCODE) { throw 'SaverHotkey.exe did not compile' }

$desktop = 'HKCU:\Control Panel\Desktop'
$backup = Join-Path $target 'previous-screensaver.txt'
if (-not (Test-Path $backup)) {
    Get-ItemProperty $desktop | Select-Object 'SCRNSAVE.EXE', ScreenSaveActive, ScreenSaveTimeOut, ScreenSaverIsSecure |
        Format-List | Out-File $backup
}
Set-ItemProperty $desktop 'SCRNSAVE.EXE' "$target\MatrixRain.scr"
Set-ItemProperty $desktop ScreenSaveActive '1'
Set-ItemProperty $desktop ScreenSaveTimeOut "$IdleSeconds"
Set-ItemProperty $desktop ScreenSaverIsSecure '1'
Set-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' MatrixRainHotkey "`"$target\SaverHotkey.exe`""

# The session caches the idle timeout, so the registry value alone waits for the next sign-in.
$user32 = Add-Type -Namespace MatrixRain -Name User32 -PassThru -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool SystemParametersInfo(uint action, uint param, IntPtr value, uint flags);
'@
[void]$user32::SystemParametersInfo(0x0011, 1, [IntPtr]::Zero, 3)
[void]$user32::SystemParametersInfo(0x000F, $IdleSeconds, [IntPtr]::Zero, 3)

Start-Process "$target\SaverHotkey.exe"
Start-Sleep -Seconds 1
if (-not (Get-Process SaverHotkey -ErrorAction SilentlyContinue)) {
    Write-Warning 'SaverHotkey exited: another program already owns Ctrl+Shift+Win+Q.'
}
Write-Output "Installed $target\MatrixRain.scr. Ctrl+Shift+Win+Q starts it; it also starts after $IdleSeconds idle seconds."
