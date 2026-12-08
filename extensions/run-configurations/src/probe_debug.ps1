$ErrorActionPreference = 'Stop'
$parent = [uint32](Get-CimInstance Win32_Process -Filter "ProcessId=$PID").ParentProcessId
if ($parent -eq 0) { throw 'Cannot identify the host process' }
Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices; public static class LatheProbe { [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow(); [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid); }'
$shell = New-Object -ComObject WScript.Shell
Start-Sleep -Milliseconds 250
[uint32]$owner = 0
$window = [LatheProbe]::GetForegroundWindow()
[void][LatheProbe]::GetWindowThreadProcessId($window, [ref]$owner)
if ($window -eq [IntPtr]::Zero -or $owner -ne $parent) { throw 'Foreground window is not owned by the extension host; no keys sent' }
$shell.SendKeys('^%+{F10}')
Write-Output 'Hotkey submitted; action not yet verified'
