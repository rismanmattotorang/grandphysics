# Starts a packed IDE, opens the Stage from the command palette and takes a picture.
# Usage: ide/open-stage-windows.ps1 path\to\grandphysics.exe picture.png
param([string]$Exe, [string]$Picture)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$data = Join-Path (Get-Location) 'data'
$app = Start-Process (Resolve-Path $Exe) -PassThru -ArgumentList "--user-data-dir `"$data`" examples/spring-pendulum.gpscene.json"
Start-Sleep 25
if ($app.HasExited) { Get-ChildItem $data -Recurse -Filter *.log | Get-Content; throw "The application stopped with code $($app.ExitCode)." }
(New-Object -ComObject WScript.Shell).AppActivate($app.Id) | Out-Null
Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait('^+p')
Start-Sleep 2
[System.Windows.Forms.SendKeys]::SendWait('stage: open to the side')
Start-Sleep 2
[System.Windows.Forms.SendKeys]::SendWait('{ENTER}')
Start-Sleep 8
$area = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$image = New-Object System.Drawing.Bitmap $area.Width, $area.Height
[System.Drawing.Graphics]::FromImage($image).CopyFromScreen($area.Location, [System.Drawing.Point]::Empty, $area.Size)
$image.Save((Join-Path (Get-Location) $Picture))
Get-ChildItem $data -Recurse -Filter *.log | Get-Content -Tail 40
if ($app.HasExited) { throw 'The application stopped by itself.' }
Stop-Process $app
