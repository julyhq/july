#!/usr/bin/env pwsh
# Windows post-test cleanup script

param(
    [string]$IsNightly = "false"
)

Write-Host "Cleaning up after tests..."

# This deletes July's app and every July data folder, so it runs only on a CI
# runner, or when AUTOQA_ALLOW_CLEANUP=1 says this machine's July data may go.
if ($env:GITHUB_ACTIONS -ne "true" -and $env:AUTOQA_ALLOW_CLEANUP -ne "1") {
    Write-Error "Refusing to clean up: this deletes July and all its data. Set AUTOQA_ALLOW_CLEANUP=1 to allow it outside CI."
    exit 1
}

# Stop July (regular and nightly). Exact names, so nothing else is matched.
foreach ($name in @("July", "July-nightly", "jan-llama-worker")) {
    Get-Process -Name $name -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
}

# Remove July's data folders (regular and nightly)
$dataFolders = @(
    "$env:APPDATA\July",
    "$env:APPDATA\July-nightly",
    "$env:APPDATA\io.github.julyhq.July",
    "$env:APPDATA\io.github.julyhq.July.nightly",
    "$env:LOCALAPPDATA\io.github.julyhq.July",
    "$env:LOCALAPPDATA\io.github.julyhq.July.nightly"
)
foreach ($folder in $dataFolders) {
    if (Test-Path $folder) {
        Write-Host "Removing $folder"
        Remove-Item -Path $folder -Recurse -Force -ErrorAction SilentlyContinue
    }
}

# Uninstall July silently. The NSIS installer's folder name isn't pinned in
# July's config, so look in both places Tauri installers use.
$isNightly = [System.Convert]::ToBoolean($IsNightly)
$product = if ($isNightly) { "July-nightly" } else { "July" }
foreach ($installPath in @("$env:LOCALAPPDATA\$product", "$env:LOCALAPPDATA\Programs\$product")) {
    $uninstallerPath = "$installPath\uninstall.exe"
    if (Test-Path $uninstallerPath) {
        Write-Host "Running $uninstallerPath silently..."
        Start-Process -FilePath $uninstallerPath -ArgumentList "/S" -Wait -NoNewWindow -ErrorAction SilentlyContinue
    }
    if (Test-Path $installPath) {
        Write-Host "Removing installation directory: $installPath"
        Remove-Item -Path $installPath -Recurse -Force -ErrorAction SilentlyContinue
    }
}

# Clean up the downloaded installer
$installerPath = "$env:TEMP\july-installer.exe"
if (Test-Path $installerPath) {
    Remove-Item -Path $installerPath -Force -ErrorAction SilentlyContinue
}

Write-Host "Cleanup completed"
