#Requires -Version 5.1
<#
.SYNOPSIS
Builds the `july` agent CLI from this checkout and installs it on Windows.

.DESCRIPTION
The PowerShell counterpart of install-july-agent.sh. July publishes no CLI
builds yet, so building from source is the only way to install it. Builds from
source have no update channel embedded, so `july update` does nothing.

.EXAMPLE
.\scripts\install-july-agent.ps1
.EXAMPLE
.\scripts\install-july-agent.ps1 -AddToPath
#>
[CmdletBinding()]
param(
  # Install directory. Defaults to $env:JAN_INSTALL_DIR, else a per-user
  # location that needs no elevation.
  [string]$Dir,
  # Accepted for compatibility; building from source is the only mode.
  [switch]$Source,
  # Append the install directory to the user PATH (persisted, not just this session).
  [switch]$AddToPath
)

$ErrorActionPreference = 'Stop'

$BinaryName = 'july.exe'

if (-not $Dir) {
  if ($env:JAN_INSTALL_DIR) {
    $Dir = $env:JAN_INSTALL_DIR
  } else {
    # Same place as install-july-agent.sh (and uv's Windows installer). Never the
    # desktop app's %LOCALAPPDATA%\Programs\July: its updater runs the old
    # uninstaller, which deletes that whole directory.
    $Dir = Join-Path $env:USERPROFILE '.local\bin'
  }
}
function ConvertTo-FullPath {
  param([string]$Path)
  try {
    # Resolves against PowerShell's location, not the process directory, and
    # works for paths that do not exist yet.
    $p = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Path)
    return [IO.Path]::GetFullPath($p).TrimEnd('\')
  } catch {
    return $Path.TrimEnd('\')
  }
}

# The desktop uninstaller, which every app update runs, ends with
# `RMDir /r "$INSTDIR"`, so nothing at or under the app's directory survives,
# and that directory may not exist yet. The app installs as July or
# July-<channel>; matching that segment rather than a bare `July*` keeps
# unrelated folders usable.
function Test-DesktopAppDir {
  param([string]$Path)
  $full = ConvertTo-FullPath $Path
  $roots = @($env:ProgramFiles, $env:ProgramW6432)
  if ($env:LOCALAPPDATA) { $roots += Join-Path $env:LOCALAPPDATA 'Programs' }
  foreach ($root in $roots) {
    if (-not $root) { continue }
    $prefix = (ConvertTo-FullPath $root) + '\'
    if ($full.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase)) {
      $segment = $full.Substring($prefix.Length).Split('\')[0]
      if ($segment -eq 'July' -or $segment -like 'July-*') { return $true }
    }
  }
  # Catches a desktop install in a custom location.
  return (Test-Path -LiteralPath (Join-Path $Path 'uninstall.exe')) -and
         (Test-Path -LiteralPath (Join-Path $Path 'resources'))
}

if (Test-DesktopAppDir $Dir) {
  throw "$Dir is (or is inside) the July desktop app's install directory, which is deleted on every app update; choose another -Dir"
}

function Install-Binary {
  param([Parameter(Mandatory)][string]$Source, [string]$Label)

  New-Item -ItemType Directory -Force -Path $Dir | Out-Null
  $dest = Join-Path $Dir $BinaryName

  # A running executable cannot be overwritten, but it can be renamed; the
  # stale copy is removed on the next install.
  $backup = "$dest.old"
  if (Test-Path -LiteralPath $backup) {
    Remove-Item -LiteralPath $backup -Force -ErrorAction SilentlyContinue
  }
  if (Test-Path -LiteralPath $dest) {
    try {
      Remove-Item -LiteralPath $dest -Force
    } catch {
      Move-Item -LiteralPath $dest -Destination $backup -Force
      Write-Warning "$BinaryName was in use; the previous copy is at $backup"
    }
  }
  Copy-Item -LiteralPath $Source -Destination $dest -Force

  if ($Label) {
    Write-Host "installed $dest ($Label)"
  } else {
    Write-Host "installed $dest"
  }

  $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
  if ($AddToPath) {
    if (($userPath -split ';') -notcontains $Dir) {
      if (Add-ToUserPath -Key ([Microsoft.Win32.Registry]::CurrentUser) -Entry $Dir) {
        Write-Host "added $Dir to your user PATH; open a new terminal to pick it up"
      }
    } else {
      Write-Host "$Dir is already on your user PATH"
    }
  }

  # The binary can be in place and still not be what `july` runs: a directory
  # earlier on PATH may hold another july.exe (see Get-PathWarning).
  $warning = Get-PathWarning -Dir $Dir -Dest $dest -AddToPathRequested:$AddToPath `
    -MachinePath ([Environment]::GetEnvironmentVariable('Path', 'Machine')) `
    -UserPath ([Environment]::GetEnvironmentVariable('Path', 'User'))
  if ($warning) { Write-Warning $warning }
}

# Returns $true once Entry is appended to <Key>\Environment\Path, or $false,
# with a warning, when the value cannot be edited safely. The binary is
# already installed by then, so failing here must not abort the script.
function Add-ToUserPath {
  param([Parameter(Mandatory)][Microsoft.Win32.RegistryKey]$Key, [Parameter(Mandatory)][string]$Entry)
  $manual = "add $Entry to your user PATH yourself (System Properties > Advanced > Environment Variables)"
  try {
    # Edit the raw registry value rather than SetEnvironmentVariable, which
    # rewrites Path as REG_SZ with every %VAR% expanded (janhq/jan#9096).
    $envKey = $Key.CreateSubKey('Environment')
    try {
      $raw = $envKey.GetValue('Path', $null, 'DoNotExpandEnvironmentNames')
      $kind = if ($null -ne $raw) { $envKey.GetValueKind('Path') } else { 'ExpandString' }
      # A REG_MULTI_SZ or REG_BINARY Path is already damaged; rewriting it as a
      # string could lose whatever it holds, so leave it for the user.
      if (($kind -ne 'String' -and $kind -ne 'ExpandString') -or
          ($null -ne $raw -and $raw -isnot [string])) {
        Write-Warning "your user Path is stored as $kind rather than a string, so it was left alone; $manual"
        return $false
      }
      $updated = if ([string]::IsNullOrEmpty($raw)) { $Entry } else { "$($raw.TrimEnd(';'));$Entry" }
      $envKey.SetValue('Path', $updated, $kind)
    } finally {
      $envKey.Close()
    }
  } catch {
    Write-Warning "could not update your user Path ($($_.Exception.Message)); $manual"
    return $false
  }
  # Deleting a variable that does not exist leaves the registry alone but makes
  # .NET broadcast WM_SETTINGCHANGE, so new terminals see the new Path. It has
  # to be [NullString]::Value: PowerShell passes $null to a string parameter
  # as "", which .NET Framework treats as a delete but .NET 10 (PowerShell 7.6)
  # stores as an empty variable.
  [Environment]::SetEnvironmentVariable('JULY_INSTALL_PATH_REFRESH', [NullString]::Value, 'User')
  return $true
}

# The directory a new terminal runs `july` from: the machine Path, then the
# user Path, each entry expanded, PATHEXT order within a directory.
function Find-JulyOnPath {
  param([string]$MachinePath, [string]$UserPath)
  $exts = @(if ($env:PATHEXT) { $env:PATHEXT -split ';' | Where-Object { $_ } } else { '.COM', '.EXE', '.BAT', '.CMD' })
  $scopes = @(@{ Name = 'system'; Value = $MachinePath }, @{ Name = 'user'; Value = $UserPath })
  foreach ($scope in $scopes) {
    foreach ($entry in ("$($scope.Value)" -split ';')) {
      $d = [Environment]::ExpandEnvironmentVariables($entry.Trim().Trim('"'))
      if (-not $d) { continue }
      foreach ($ext in $exts) {
        # [IO.File]::Exists rather than Test-Path/Join-Path, which throw on a
        # missing drive or a malformed entry.
        $file = "july$($ext.ToLowerInvariant())"
        try { $hit = [IO.File]::Exists([IO.Path]::Combine($d, $file)) } catch { $hit = $false }
        if ($hit) { return [pscustomobject]@{ Dir = $d; File = [IO.Path]::Combine($d, $file); Scope = $scope.Name } }
      }
    }
  }
  return $null
}

# A warning for when a new terminal would not run Dest as `july`, or $null.
function Get-PathWarning {
  param([string]$Dir, [string]$Dest, [string]$MachinePath, [string]$UserPath, [switch]$AddToPathRequested)
  $target = ConvertTo-FullPath $Dir
  $listed = @("$MachinePath;$UserPath" -split ';' | Where-Object { $_.Trim() } |
    ForEach-Object { ConvertTo-FullPath ([Environment]::ExpandEnvironmentVariables($_.Trim().Trim('"'))) })
  if ($listed -notcontains $target) {
    # With -AddToPath, Add-ToUserPath has already said why it is missing.
    if ($AddToPathRequested) { return $null }
    return "$Dir is not on your PATH, so ``july`` will not be found; re-run with -AddToPath or add it yourself"
  }
  $winner = Find-JulyOnPath -MachinePath $MachinePath -UserPath $UserPath
  if (-not $winner -or (ConvertTo-FullPath $winner.Dir) -eq $target) { return $null }

  $msg = "``july`` in a new terminal will run $($winner.File), not $Dest, because $($winner.Dir) comes earlier on your $($winner.Scope) PATH. "
  $msg += 'Remove that entry from your PATH'
  $msg += if ($winner.Scope -eq 'user') { ", or move it after $Dir." } else { ' (the system PATH needs an administrator).' }
  return $msg
}

function Install-FromSource {
  if (-not $PSCommandPath) {
    throw 'run this script from a checkout of the July repository: it builds the CLI from source'
  }
  $RepoRoot = Split-Path -Parent (Split-Path -Parent $PSCommandPath)
  if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw 'cargo not found; install Rust first'
  }
  Write-Host "building the CLI from $RepoRoot (release)"
  Push-Location (Join-Path $RepoRoot 'src-tauri\jan-cli')
  try {
    # The CLI and the desktop app are mutually exclusive feature configs, so
    # the default features must stay off.
    cargo build --no-default-features --features cli --release
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed with exit code $LASTEXITCODE" }
  } finally {
    Pop-Location
  }
  $built = Join-Path $RepoRoot "src-tauri\target\release\$BinaryName"
  if (-not (Test-Path -LiteralPath $built)) { throw "expected a binary at $built" }
  Install-Binary -Source $built
}

Install-FromSource
