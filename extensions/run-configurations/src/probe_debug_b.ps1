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

Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$target = 'LatheProbe-B-84D2'
$placeholder = 'Find a debug task, or debug a command'
$root = [System.Windows.Automation.AutomationElement]::FromHandle($window)
if ($null -eq $root -or $root.Current.ProcessId -ne $parent) { throw 'No matching UI Automation window; no scenario invoked' }
$name = [System.Windows.Automation.AutomationElement]::NameProperty
$help = [System.Windows.Automation.AutomationElement]::HelpTextProperty
$control = [System.Windows.Automation.AutomationElement]::ControlTypeProperty
$edit = [System.Windows.Automation.ControlType]::Edit
$list = [System.Windows.Automation.ControlType]::ListItem
$markerCondition = [System.Windows.Automation.AndCondition]::new(
    [System.Windows.Automation.PropertyCondition]::new($control, $edit),
    [System.Windows.Automation.OrCondition]::new(
        [System.Windows.Automation.PropertyCondition]::new($name, $placeholder),
        [System.Windows.Automation.PropertyCondition]::new($help, $placeholder)))
$rowCondition = [System.Windows.Automation.AndCondition]::new(
    [System.Windows.Automation.PropertyCondition]::new($control, $list),
    [System.Windows.Automation.PropertyCondition]::new($name, $target))
$tree = [System.Windows.Automation.TreeWalker]::RawViewWalker
$scope = [System.Windows.Automation.TreeScope]::Descendants
$deadline = [Diagnostics.Stopwatch]::StartNew()
$last = 'debug search field is not exposed'
while ($deadline.ElapsedMilliseconds -lt 1800) {
    if ((Test-HostForeground) -ne $window) { throw 'Foreground window changed; no scenario invoked' }
    $markers = $root.FindAll($scope, $markerCondition)
    if ($markers.Count -eq 1) {
        $marker = $markers[0]
        $focused = [System.Windows.Automation.AutomationElement]::FocusedElement
        if ($null -ne $focused -and [System.Windows.Automation.Automation]::Compare($marker, $focused)) {
            # Search only ancestors of the verified focused debug edit, never the entire window.
            # Require the exact label to be unique in the window too, including recent entries.
            $all = $root.FindAll($scope, $rowCondition)
            if ($all.Count -eq 1) {
                $ancestor = $tree.GetParent($marker)
                for ($depth=0; $depth -lt 12 -and $null -ne $ancestor -and -not [System.Windows.Automation.Automation]::Compare($ancestor, $root); $depth++) {
                    $rows = $ancestor.FindAll($scope, $rowCondition)
                    if ($rows.Count -eq 1 -and [System.Windows.Automation.Automation]::Compare($rows[0], $all[0])) {
                        $row = $rows[0]
                        $pattern = $null
                        if (-not $row.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$pattern)) {
                            throw "Exact scenario $target is exposed, but has no InvokePattern; no scenario invoked"
                        }
                        if (-not $row.Current.IsEnabled -or $row.Current.IsOffscreen -or $row.Current.Name -cne $target -or $row.Current.ProcessId -ne $parent) { throw 'Scenario row no longer valid; no scenario invoked' }
                        # Recheck uniqueness, focus and foreground immediately before the single invoke.
                        $again = $root.FindAll($scope, $rowCondition)
                        if ($again.Count -ne 1 -or -not [System.Windows.Automation.Automation]::Compare($row, $again[0])) { throw 'Scenario identity changed; no scenario invoked' }
                        $focused = [System.Windows.Automation.AutomationElement]::FocusedElement
                        if ($null -eq $focused -or -not [System.Windows.Automation.Automation]::Compare($marker, $focused) -or (Test-HostForeground) -ne $window) { throw 'Debug picker lost focus; no scenario invoked' }
                        $pattern.Invoke()
                        Write-Output "UIA InvokePattern submitted for exact $target; actual launch NOT verified; elapsed=$($clock.ElapsedMilliseconds)ms"
                        exit 0
                    }
                    $ancestor = $tree.GetParent($ancestor)
                }
                $last = 'exact row has no verified common picker container'
            } else { $last = "exact scenario row count=$($all.Count) (requires 1)" }
        } else { $last = 'debug search field is not focused' }
    } else { $last = "debug search field count=$($markers.Count) (requires 1)" }
    Start-Sleep -Milliseconds 50
}
throw "Addressed debug unavailable: $last. No scenario invoked; select manually or dismiss."
