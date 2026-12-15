#!/usr/bin/env pwsh
# Windows install script for the July app

param(
    [string]$IsNightly = "false"
)

$installerPath = "$env:TEMP\july-installer.exe"
$isNightly = [System.Convert]::ToBoolean($IsNightly)

Write-Host "Installing July app..."
Write-Host "Is nightly build: $isNightly"

# Try silent installation first
try {
    Start-Process -FilePath $installerPath -ArgumentList "/S" -Wait -NoNewWindow
    Write-Host "July app installed silently"
}
catch {
    Write-Host "Silent installation failed, trying normal installation..."
    Start-Process -FilePath $installerPath -Wait -NoNewWindow
}

# Wait a bit for installation to complete
Start-Sleep -Seconds 10

Write-Host "[INFO] Waiting for July app first initialization (120 seconds)..."
Write-Host "This allows July to complete its initial setup and configuration"
Start-Sleep -Seconds 120
Write-Host "[SUCCESS] Initialization wait completed"

# Find the installed executable. The NSIS installer's folder name isn't pinned
# in July's config, so look in both places Tauri installers use.
$product = if ($isNightly) { "July-nightly" } else { "July" }
$processName = "$product.exe"
$candidates = @(
    "$env:LOCALAPPDATA\$product\$product.exe",
    "$env:LOCALAPPDATA\Programs\$product\$product.exe"
)
$defaultJanPath = $candidates | Where-Object { Test-Path $_ } | Select-Object -First 1

if ($defaultJanPath) {
    Write-Host "July app installed successfully at: $defaultJanPath"
    Write-Output "JAN_APP_PATH=$defaultJanPath" >> $env:GITHUB_ENV
    Write-Output "JAN_PROCESS_NAME=$processName" >> $env:GITHUB_ENV
} else {
    Write-Warning "July app not found at: $($candidates -join ', ')"
    Write-Host "Will auto-detect during test run"
}
