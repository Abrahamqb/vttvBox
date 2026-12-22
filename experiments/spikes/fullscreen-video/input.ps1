# Prueba de clic y foco con entrada real de Windows (mueve el raton unos segundos; se cierra sola).
# Supone una pantalla de 1920x1080 en pantalla completa (el spike la entra al segundo 1).
param([string]$Exe = "$PSScriptRoot\..\..\..\target\release\spike-fullscreen-video.exe")
Add-Type -TypeDefinition @"
using System.Runtime.InteropServices;
public class In {
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int dx, int dy, uint d, System.UIntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte sc, uint f, System.UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(System.IntPtr h);
}
"@
function Click($x, $y) { [In]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 150; [In]::mouse_event(2,0,0,0,[UIntPtr]::Zero); Start-Sleep -Milliseconds 60; [In]::mouse_event(4,0,0,0,[UIntPtr]::Zero); Start-Sleep -Milliseconds 300 }
function Key($vk) { [In]::keybd_event($vk,0,0,[UIntPtr]::Zero); Start-Sleep -Milliseconds 60; [In]::keybd_event($vk,0,2,[UIntPtr]::Zero); Start-Sleep -Milliseconds 400 }
$out = [IO.Path]::GetTempFileName()
$p = Start-Process -FilePath $Exe -ArgumentList "--secs 16 --controls on --blur on --fs 1" -RedirectStandardOutput $out -PassThru
Start-Sleep -Seconds 5
[In]::SetForegroundWindow($p.MainWindowHandle) | Out-Null
Click 56 1032      # Pausa (banda)          -> clicks_band +1
Click 130 1032     # -10 s (banda)          -> clicks_band +1
Click 1000 1032    # fondo de la banda      -> no debe llegar al video
Click 1730 820     # Elegir (panel)         -> clicks_panel +1
Click 1730 920     # fondo del panel        -> clicks_panel_bg +1, no al video
Click 900 500      # video                  -> clicks_video +1
Key 0x20           # Espacio                -> keys_space +1
Key 0x46           # F (sale de pantalla completa) -> keys_f +1
$p.WaitForExit()
Get-Content $out | Where-Object { $_ -match '^(RESULT|FS)' }
Remove-Item $out -ErrorAction SilentlyContinue
