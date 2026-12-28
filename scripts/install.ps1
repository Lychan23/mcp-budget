$ErrorActionPreference = "Stop"

$Repo = if ($env:MCP_BUDGET_REPO) { $env:MCP_BUDGET_REPO } else { "Lychan23/mcp-budget" }
$InstallDir = if ($env:MCP_BUDGET_INSTALL_DIR) { $env:MCP_BUDGET_INSTALL_DIR } else { Join-Path $env:LOCALAPPDATA "Programs\mcp-budget" }
$Archive = "mcp-budget-x86_64-pc-windows-msvc.zip"

if ($env:MCP_BUDGET_VERSION) {
    $Url = "https://github.com/$Repo/releases/download/$($env:MCP_BUDGET_VERSION)/$Archive"
} else {
    $Url = "https://github.com/$Repo/releases/latest/download/$Archive"
}

$TempDir = Join-Path ([System.IO.Path]::GetTempPath()) ([System.Guid]::NewGuid().ToString())
New-Item -ItemType Directory -Force -Path $TempDir | Out-Null

try {
    $ZipPath = Join-Path $TempDir $Archive
    Write-Host "Downloading mcp-budget..."
    Invoke-WebRequest -Uri $Url -OutFile $ZipPath

    Expand-Archive -Path $ZipPath -DestinationPath $TempDir -Force
    New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
    Copy-Item -Path (Join-Path $TempDir "mcp-budget.exe") -Destination (Join-Path $InstallDir "mcp-budget.exe") -Force

    $UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
    if ($UserPath -notlike "*$InstallDir*") {
        [Environment]::SetEnvironmentVariable("Path", "$UserPath;$InstallDir", "User")
        $env:Path = "$env:Path;$InstallDir"
        Write-Host "Added $InstallDir to your User PATH. Restart your terminal if mcp-budget is not found."
    }

    Write-Host "Installed mcp-budget to $InstallDir\mcp-budget.exe"
} finally {
    Remove-Item -Path $TempDir -Recurse -Force -ErrorAction SilentlyContinue
}