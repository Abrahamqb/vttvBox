# Ejecuta una configuracion del spike y muestrea CPU y memoria del proceso cada segundo.
# Uso: powershell -File run.ps1 -Name base -Args "--secs 20 --controls on"  [-Shot ruta.png]
param([string]$Name, [string]$ExeArgs, [string]$Exe = "$PSScriptRoot\..\..\..\target\release\spike-fullscreen-video.exe", [string]$Shot = "", [int]$ShotAt = 6)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$out = [IO.Path]::GetTempFileName()
$p = Start-Process -FilePath $Exe -ArgumentList $ExeArgs -RedirectStandardOutput $out -PassThru -WindowStyle Normal
$cpu = @(); $ws = @(); $prev = 0.0; $i = 0
$ncpu = [Environment]::ProcessorCount
while (-not $p.HasExited) {
    Start-Sleep -Seconds 1; $i++
    try { $p.Refresh(); $t = $p.TotalProcessorTime.TotalSeconds; $cpu += ($t - $prev) * 100.0; $prev = $t; $ws += $p.WorkingSet64 / 1MB } catch {}
    if ($Shot -and $i -eq $ShotAt) {
        $b = [Windows.Forms.Screen]::PrimaryScreen.Bounds
        $bmp = New-Object Drawing.Bitmap $b.Width, $b.Height
        [Drawing.Graphics]::FromImage($bmp).CopyFromScreen($b.Location, [Drawing.Point]::Empty, $b.Size)
        $bmp.Save($Shot, [Drawing.Imaging.ImageFormat]::Png)
    }
}
$s = $cpu | Select-Object -Skip 2   # sin el arranque
$avg = ($s | Measure-Object -Average).Average; $max = ($s | Measure-Object -Maximum).Maximum
$wsmax = ($ws | Measure-Object -Maximum).Maximum
Get-Content $out | Where-Object { $_ -match '^(RESULT|FS|PERSEC)' }
"SAMPLER name=$Name cpu_avg_pct_of_one_core={0:N0} cpu_max_pct_of_one_core={1:N0} cpu_avg_pct_of_machine={2:N1} ws_max_mb={3:N0}" -f $avg, $max, ($avg / $ncpu), $wsmax
Remove-Item $out -ErrorAction SilentlyContinue
