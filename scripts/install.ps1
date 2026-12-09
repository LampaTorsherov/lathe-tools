# Run from the extracted runner artifact, with Lathe closed. No downloads or build.
param(
    [string]$ExtensionsRoot = (Join-Path $env:LOCALAPPDATA 'Lathe\extensions'),
    [ValidateSet('Prompt','Check','Install')][string]$KeymapMode = 'Prompt'
)
$ErrorActionPreference = 'Stop'
if (Get-Process lathe-editor -ErrorAction SilentlyContinue) { throw 'Close Lathe completely before installation.' }
$source = $PSScriptRoot
$root = [IO.Path]::GetFullPath($ExtensionsRoot)
$installed = Join-Path $root 'installed'
$dest = Join-Path $installed 'lathe-run-configurations'
if ([IO.Path]::GetFullPath($source).TrimEnd('\') -eq $dest.TrimEnd('\')) { throw 'Run this script from the extracted artifact, not the installed folder.' }
$manifest = Get-Content -LiteralPath (Join-Path $source 'extension.toml') -Raw
if ($manifest -notmatch 'version\s*=\s*"0\.6\.0"' -or $manifest -match '\[\[capabilities\]\]') { throw 'Expected unmodified 0.6.0 artifact manifest.' }
$ops = @('ping','capabilities','guard','panel','debug-picker','publish','cleanup-list','cleanup','import-dialog','export-dialog')
$grants = @()
foreach ($arch in @('x86_64','aarch64')) {
    $rel = "native/windows-$arch/lathe-host-bridge.exe"
    if (-not (Test-Path -LiteralPath (Join-Path $source $rel) -PathType Leaf)) { throw "Missing packaged binary: $rel" }
    $exe = (Join-Path $dest $rel).Replace('\','/')
    $literal = ConvertTo-Json -InputObject $exe -Compress
    foreach ($op in $ops) {
        $manifest += "`n[[capabilities]]`nkind = `"process:exec`"`ncommand = $literal`nargs = [`"$op`"]`n"
        $grants += @{ kind='process:exec'; command=$exe; args=@($op) }
    }
}
$utf8 = New-Object System.Text.UTF8Encoding($false)
New-Item -ItemType Directory -Force -Path $installed | Out-Null
$stamp = [Guid]::NewGuid().ToString('N')
$stage = Join-Path $root "host-bridge-stage-$stamp"
$backup = Join-Path $root "host-bridge-previous-$stamp"
try {
    Copy-Item -LiteralPath $source -Destination $stage -Recurse
    [IO.File]::WriteAllText((Join-Path $stage 'extension.toml'), $manifest, $utf8)
    [IO.File]::WriteAllText((Join-Path $stage 'host-bridge-grants.json'), (ConvertTo-Json -InputObject $grants -Depth 4), $utf8)
    if (Test-Path -LiteralPath $dest) { Move-Item -LiteralPath $dest -Destination $backup }
    try { Move-Item -LiteralPath $stage -Destination $dest }
    catch { if (Test-Path -LiteralPath $backup) { Move-Item -LiteralPath $backup -Destination $dest }; throw }
} finally { if (Test-Path -LiteralPath $stage) { Remove-Item -LiteralPath $stage -Recurse -Force } }
Write-Host "Installed $dest"
if (Test-Path -LiteralPath $backup) { Write-Host "Previous extension retained: $backup" }
Write-Host "Work directory untouched. If process grants are restricted, merge entries from $dest\host-bridge-grants.json into granted_extension_capabilities in user settings. Do not replace unrelated grants."

# Installer-only operations; never add keymap-install to extension grants.
# A custom install root may refer to a different config directory; don't guess.
if ($root.TrimEnd('\') -ne [IO.Path]::GetFullPath((Join-Path $env:LOCALAPPDATA 'Lathe\extensions')).TrimEnd('\')) {
    Write-Warning 'Custom extension root: merge the documented F9/F10 keymap entries manually.'
} else {
    try {
        $arch = if ($env:PROCESSOR_ARCHITEW6432) { $env:PROCESSOR_ARCHITEW6432 } else { $env:PROCESSOR_ARCHITECTURE }
        $platform = switch ($arch) { 'AMD64' {'x86_64'} 'ARM64' {'aarch64'} default { throw "Unsupported client architecture: $arch" } }
        $bridge = Join-Path $dest "native/windows-$platform/lathe-host-bridge.exe"
        $reply = (& $bridge keymap-check | Out-String) | ConvertFrom-Json
        if ($LASTEXITCODE -ne 0 -or -not $reply.ok -or $reply.protocol -ne 1 -or $reply.version -ne "0.6.0") { throw "Keymap check: $($reply.error)" }
        Write-Host "Keymap: F9=$($reply.data.f9); F10=$($reply.data.f10)"
        if ($reply.data.can_install -eq $true) {
            $add = $KeymapMode -eq 'Install'
            if ($KeymapMode -eq 'Prompt') { $add = (Read-Host 'Add missing Lathe Tools keybindings, preserving existing keymap? [y/N]') -match '^(y|yes)$' }
            if ($add) {
                $result = (& $bridge keymap-install | Out-String) | ConvertFrom-Json
                if ($LASTEXITCODE -ne 0 -or -not $result.ok) { throw "Keymap install: $($result.error)" }
                Write-Host "Keymap ready. Changed=$($result.data.changed); backup=$($result.data.backup)"
            } else { Write-Warning 'Missing F9/F10 bindings: merge the documented entries before using Manage or Debug.' }
        } elseif ($reply.data.f9 -ne 'present' -or $reply.data.f10 -ne 'present') {
            Write-Warning 'Conflicting keymap entries; nothing changed. Resolve manually before using Manage or Debug.'
        }
    } catch { Write-Warning "Keymap setup incomplete; extension installed. $($_.Exception.Message)" }
}
