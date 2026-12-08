$ErrorActionPreference = 'Stop'
$clock = [Diagnostics.Stopwatch]::StartNew()
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class LatheProbeNative {
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    private struct Entry {
        public uint Size, Usage, Pid;
        public UIntPtr DefaultHeap;
        public uint ModuleId, Threads, ParentPid;
        public int Priority;
        public uint Flags;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 260)] public string Exe;
    }
    [DllImport("kernel32.dll", SetLastError = true)] private static extern IntPtr CreateToolhelp32Snapshot(uint flags, uint pid);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, ExactSpelling = true, SetLastError = true)] private static extern bool Process32FirstW(IntPtr snapshot, ref Entry entry);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, ExactSpelling = true, SetLastError = true)] private static extern bool Process32NextW(IntPtr snapshot, ref Entry entry);
    [DllImport("kernel32.dll")] private static extern bool CloseHandle(IntPtr handle);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    public static uint Parent(uint pid) {
        IntPtr snapshot = CreateToolhelp32Snapshot(2, 0);
        if (snapshot == new IntPtr(-1)) return 0;
        try {
            Entry e = new Entry(); e.Size = (uint)Marshal.SizeOf(typeof(Entry));
            if (!Process32FirstW(snapshot, ref e)) return 0;
            do { if (e.Pid == pid) return e.ParentPid; } while (Process32NextW(snapshot, ref e));
            return 0;
        } finally { CloseHandle(snapshot); }
    }
}
'@
$compile = $clock.ElapsedMilliseconds
$parent = [LatheProbeNative]::Parent([uint32]$PID)
if ($parent -eq 0) { throw 'Cannot identify direct host process' }
$parentTime = $clock.ElapsedMilliseconds - $compile
$shell = [Activator]::CreateInstance([Type]::GetTypeFromProgID('WScript.Shell', $true))
$com = $clock.ElapsedMilliseconds - $compile - $parentTime
function Test-HostForeground {
    [uint32]$owner = 0
    $window = [LatheProbeNative]::GetForegroundWindow()
    $thread = [LatheProbeNative]::GetWindowThreadProcessId($window, [ref]$owner)
    if ($window -eq [IntPtr]::Zero -or $thread -eq 0 -or $owner -ne $parent) { throw 'Foreground window is not owned by the extension host; no further action' }
    return $window
}
$window = Test-HostForeground
$before = $clock.ElapsedMilliseconds
$shell.SendKeys('^%+{F10}')
$sent = $clock.ElapsedMilliseconds
Write-Output "native: compile=${compile}ms parent=${parentTime}ms COM=${com}ms guard=$($before-$compile-$parentTime-$com)ms send=$($sent-$before)ms script=${sent}ms"
