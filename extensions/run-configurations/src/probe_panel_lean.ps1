$ErrorActionPreference = 'Stop'
$clock = [Diagnostics.Stopwatch]::StartNew()
Add-Type -AssemblyName System.Management
Add-Type -AssemblyName WindowsBase
$flags = [Reflection.BindingFlags]'Static, Public, NonPublic'
$native = [System.Windows.Threading.Dispatcher].Assembly.GetType('MS.Win32.UnsafeNativeMethods', $true)
$fg = $native.GetMethod('GetForegroundWindow', $flags, $null, [Type[]]@(), $null)
$ownerMethod = $native.GetMethod('GetWindowThreadProcessId', $flags, $null, [Type[]]@([Runtime.InteropServices.HandleRef], [int].MakeByRefType()), $null)
if ($null -eq $fg -or $null -eq $ownerMethod) { throw 'Installed WindowsBase lacks the required interop signatures; use native probe instead' }
$load = $clock.ElapsedMilliseconds
$obj = [System.Management.ManagementObject]::new("Win32_Process.Handle='$PID'")
try { $obj.Get(); $parent = [int]$obj['ParentProcessId'] } finally { $obj.Dispose() }
if ($parent -le 0) { throw 'Cannot identify direct host process' }
$parentTime = $clock.ElapsedMilliseconds - $load
$shell = [Activator]::CreateInstance([Type]::GetTypeFromProgID('WScript.Shell', $true))
$com = $clock.ElapsedMilliseconds - $load - $parentTime
$window = [IntPtr]$fg.Invoke($null, [object[]]@())
if ($window -eq [IntPtr]::Zero) { throw 'No foreground window; no keys sent' }
$handle = [Runtime.InteropServices.HandleRef]::new($null, $window)
[object[]]$argv = @($handle, [int]0)
$thread = $ownerMethod.Invoke($null, $argv)
if ($thread -eq 0 -or [int]$argv[1] -ne $parent) { throw 'Foreground window is not owned by the extension host; no keys sent' }
$before = $clock.ElapsedMilliseconds
$shell.SendKeys('^%+{F9}')
$sent = $clock.ElapsedMilliseconds
Write-Output "lean: assemblies=${load}ms parent=${parentTime}ms COM=${com}ms guard=$($before-$load-$parentTime-$com)ms send=$($sent-$before)ms script=${sent}ms"
