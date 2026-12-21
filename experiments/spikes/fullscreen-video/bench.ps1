# Matriz de mediciones de V2. Uso: powershell -File bench.ps1 -Media <carpeta con prueba.mp4, prueba.mkv y hls/index.m3u8> -Set a|b
param([string]$Media, [string]$Set = "a")
$r = "$PSScriptRoot\run.ps1"
$mp4 = "$Media/prueba.mp4"; $mkv = "$Media/prueba.mkv"; $hls = "$Media/hls/index.m3u8"
function Run($n, $a) { Write-Output "--- $n : $a"; & powershell -NoProfile -File $r -Name $n -ExeArgs $a }
if ($Set -eq "a") {
  Run "mp4-sin-controles-fs"      "--src $mp4 --secs 30 --fs 1"
  Run "mp4-controles-sin-blur-fs" "--src $mp4 --secs 60 --controls on --fs 1"
  Run "mp4-controles-blur-fs"     "--src $mp4 --secs 60 --controls on --blur on --fs 1"
  Run "mkv-controles-blur-fs"     "--src $mkv --secs 20 --controls on --blur on --fs 1"
  Run "hls-controles-blur-fs"     "--src $hls --secs 20 --controls on --blur on --fs 1"
} else {
  Run "mp4-ventana-controles"     "--src $mp4 --secs 20 --controls on --blur on --fs 0"
  Run "mp4-alternar-fs"           "--src $mp4 --secs 20 --controls on --blur on --fs 1,0,1,0,1"
  Run "1080p-timed-controles-blur" "--src $mp4 --secs 30 --w 1920 --h 1080 --controls on --blur on --fs 1"
  Run "960-untimed-sin-controles" "--src $mp4 --secs 15 --opt untimed=yes,video-sync=display-desync --fs 1"
  Run "960-untimed-controles-blur" "--src $mp4 --secs 15 --controls on --blur on --opt untimed=yes --fs 1"
  Run "1080p-untimed-controles-blur" "--src $mp4 --secs 15 --w 1920 --h 1080 --controls on --blur on --opt untimed=yes --fs 1"
  Run "2160p-buffer-untimed"      "--src $mp4 --secs 15 --w 3840 --h 2160 --controls on --blur on --opt untimed=yes --fs 1"
}
