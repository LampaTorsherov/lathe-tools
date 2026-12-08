# Run from the extracted runner artifact, with Lathe closed. No downloads or build.
param([string]$ExtensionsRoot = (Join-Path $env:LOCALAPPDATA 'Lathe\extensions'))
$ErrorActionPreference = 'Stop'
if (Get-Process lathe-editor -ErrorAction SilentlyContinue) { throw 'Close Lathe completely before installation.' }
$source = $PSScriptRoot
$root = [IO.Path]::GetFullPath($ExtensionsRoot)
$installed = Join-Path $root 'installed'
$dest = Join-Path $installed 'lathe-run-configurations'
if ([IO.Path]::GetFullPath($source).TrimEnd('\') -eq $dest.TrimEnd('\')) { throw 'Run this script from the extracted artifact, not the installed folder.' }
$manifest = Get-Content -LiteralPath (Join-Path $source 'extension.toml') -Raw
if ($manifest -notmatch 'version\s*=\s*"0\.6\.0"' -or $manifest -match '\[\[capabilities\]\]') { throw 'Expected unmodified 0.6.0 artifact manifest.' }
$ops = @('ping','capabilities','guard','panel','debug-picker','publish','cleanup-list','cleanup')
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
