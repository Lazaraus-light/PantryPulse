[CmdletBinding()]
param(
  [string]$RepoUrl = $env:PANTRYPULSE_REPO_URL,
  [string]$ProjectDir = $env:PANTRYPULSE_PROJECT_DIR,
  [string]$Branch = $env:PANTRYPULSE_BRANCH,
  [string]$HostName = $(if ($env:PANTRYPULSE_HOST_NAME) { $env:PANTRYPULSE_HOST_NAME } else { "_" }),
  [switch]$Yes,
  [switch]$SkipInstall,
  [switch]$NoPull
)

Set-StrictMode -Version 2.0
$ErrorActionPreference = "Stop"

function Write-Step {
  param([string]$Message)
  Write-Host ""
  Write-Host "==> $Message"
}

function Write-Warn {
  param([string]$Message)
  Write-Warning $Message
}

function Test-Command {
  param([string]$Name)
  return [bool](Get-Command $Name -ErrorAction SilentlyContinue)
}

function Confirm-Step {
  param([string]$Message)
  if ($Yes) {
    return $true
  }
  $answer = Read-Host "$Message [y/N]"
  return @("y", "Y", "yes", "YES") -contains $answer
}

function Invoke-Checked {
  param(
    [string]$FilePath,
    [string[]]$Arguments
  )
  & $FilePath @Arguments
  if ($LASTEXITCODE -ne 0) {
    throw "Command failed: $FilePath $($Arguments -join ' ')"
  }
}

function Add-KnownToolPaths {
  $paths = @(
    "$env:ProgramFiles\Git\cmd",
    "$env:ProgramFiles\Docker\Docker\resources\bin"
  )
  foreach ($path in $paths) {
    if ((Test-Path $path) -and ($env:Path -notlike "*$path*")) {
      $env:Path = "$env:Path;$path"
    }
  }
}

function Install-WithPackageManager {
  param(
    [string]$WingetId,
    [string]$ChocolateyId,
    [string]$FriendlyName
  )

  if ($SkipInstall) {
    throw "$FriendlyName is missing and -SkipInstall was provided."
  }
  if (-not (Confirm-Step "Install $FriendlyName now?")) {
    throw "$FriendlyName is required."
  }

  if (Test-Command winget) {
    Invoke-Checked "winget" @("install", "--id", $WingetId, "--exact", "--source", "winget", "--accept-package-agreements", "--accept-source-agreements")
    Add-KnownToolPaths
    return
  }

  if (Test-Command choco) {
    Invoke-Checked "choco" @("install", $ChocolateyId, "-y")
    Add-KnownToolPaths
    return
  }

  throw "No supported Windows package manager found. Install winget or Chocolatey, then rerun this script."
}

function Ensure-Git {
  Add-KnownToolPaths
  if (Test-Command git) {
    return
  }
  Write-Step "Git is missing."
  Install-WithPackageManager -WingetId "Git.Git" -ChocolateyId "git" -FriendlyName "Git"
  if (-not (Test-Command git)) {
    throw "Git install did not make git available on PATH. Restart PowerShell and rerun this script."
  }
}

function Ensure-Docker {
  Add-KnownToolPaths
  if ((Test-Command docker) -and (Test-DockerCompose)) {
    return
  }

  Write-Step "Docker or Docker Compose is missing."
  Install-WithPackageManager -WingetId "Docker.DockerDesktop" -ChocolateyId "docker-desktop" -FriendlyName "Docker Desktop"
  Add-KnownToolPaths
  if (-not (Test-Command docker)) {
    throw "Docker install did not make docker available on PATH. Restart PowerShell after Docker Desktop setup and rerun this script."
  }
}

function Test-DockerCompose {
  if (-not (Test-Command docker)) {
    return $false
  }
  & docker compose version *> $null
  return $LASTEXITCODE -eq 0
}

function Ensure-TraefikNetwork {
  & docker network inspect traefik *> $null
  if ($LASTEXITCODE -eq 0) {
    return
  }

  Write-Step "Creating Docker network 'traefik' for Compose."
  Invoke-Checked "docker" @("network", "create", "traefik")
}

function Start-DockerDesktop {
  $candidates = @(
    "$env:ProgramFiles\Docker\Docker\Docker Desktop.exe",
    "$env:LocalAppData\Docker\Docker Desktop.exe"
  )
  foreach ($candidate in $candidates) {
    if (Test-Path $candidate) {
      Start-Process $candidate | Out-Null
      return
    }
  }
}

function Wait-Docker {
  & docker info *> $null
  if ($LASTEXITCODE -eq 0) {
    return
  }

  Write-Step "Waiting for Docker Desktop."
  Start-DockerDesktop
  for ($i = 0; $i -lt 60; $i++) {
    Start-Sleep -Seconds 2
    & docker info *> $null
    if ($LASTEXITCODE -eq 0) {
      return
    }
  }
  throw "Docker daemon is not reachable. Start Docker Desktop, complete any setup prompts, then rerun this script."
}

function Get-DefaultProjectDir {
  $scriptRoot = Split-Path -Parent $PSCommandPath
  $repoRoot = Resolve-Path (Join-Path $scriptRoot "..")
  if (Test-Path (Join-Path $repoRoot "docker-compose.yml")) {
    return $repoRoot.Path
  }
  return (Join-Path (Get-Location) "PantryPulse")
}

function Prepare-Project {
  if ([string]::IsNullOrWhiteSpace($ProjectDir)) {
    $script:ProjectDir = Get-DefaultProjectDir
  }

  $composeFile = Join-Path $ProjectDir "docker-compose.yml"
  if (Test-Path $composeFile) {
    Write-Step "Using project at $ProjectDir"
    if ((Test-Path (Join-Path $ProjectDir ".git")) -and (-not $NoPull)) {
      if (-not [string]::IsNullOrWhiteSpace($Branch)) {
        Invoke-Checked "git" @("-C", $ProjectDir, "fetch", "origin", $Branch)
        Invoke-Checked "git" @("-C", $ProjectDir, "checkout", $Branch)
        Invoke-Checked "git" @("-C", $ProjectDir, "pull", "--ff-only", "origin", $Branch)
      } else {
        & git -C $ProjectDir pull --ff-only
        if ($LASTEXITCODE -ne 0) {
          Write-Warn "git pull failed; continuing with local checkout."
        }
      }
    }
    return
  }

  if ([string]::IsNullOrWhiteSpace($RepoUrl)) {
    throw "Project not found at $ProjectDir. Pass -RepoUrl https://github.com/OWNER/PantryPulse.git."
  }

  Write-Step "Cloning $RepoUrl into $ProjectDir"
  $parent = Split-Path -Parent $ProjectDir
  if (-not (Test-Path $parent)) {
    New-Item -ItemType Directory -Path $parent | Out-Null
  }
  Invoke-Checked "git" @("clone", $RepoUrl, $ProjectDir)
  if (-not [string]::IsNullOrWhiteSpace($Branch)) {
    Invoke-Checked "git" @("-C", $ProjectDir, "checkout", $Branch)
  }
}

function New-HexSecret {
  param([int]$ByteCount)
  $bytes = New-Object byte[] $ByteCount
  $rng = [Security.Cryptography.RNGCryptoServiceProvider]::Create()
  try {
    $rng.GetBytes($bytes)
  } finally {
    $rng.Dispose()
  }
  return (($bytes | ForEach-Object { $_.ToString("x2") }) -join "")
}

function New-Base64Secret {
  param([int]$ByteCount)
  $bytes = New-Object byte[] $ByteCount
  $rng = [Security.Cryptography.RNGCryptoServiceProvider]::Create()
  try {
    $rng.GetBytes($bytes)
  } finally {
    $rng.Dispose()
  }
  return [Convert]::ToBase64String($bytes)
}

function Set-EnvValue {
  param(
    [string]$Path,
    [string]$Key,
    [string]$Value
  )

  $lines = Get-Content -Path $Path
  $found = $false
  $updated = foreach ($line in $lines) {
    if ($line -match "^$([regex]::Escape($Key))=") {
      $found = $true
      "$Key=$Value"
    } else {
      $line
    }
  }
  if (-not $found) {
    $updated += "$Key=$Value"
  }
  $encoding = New-Object System.Text.UTF8Encoding($false)
  [System.IO.File]::WriteAllLines($Path, [string[]]$updated, $encoding)
}

function Get-EnvValue {
  param(
    [string]$Path,
    [string]$Key
  )

  foreach ($line in (Get-Content -Path $Path)) {
    if ($line.StartsWith("$Key=")) {
      return $line.Substring($Key.Length + 1)
    }
  }
  return ""
}

# Writes COMPOSE_FILE to .env, so later plain `docker compose` commands use the
# same variant. Older .env files have no COMPOSE_FILE: back then Traefik support
# was part of docker-compose.yml, so those installs keep the Traefik variant.
function Select-ComposeFiles {
  param(
    [string]$Path,
    [string]$Variant
  )

  if (-not [string]::IsNullOrEmpty((Get-EnvValue $Path "COMPOSE_FILE"))) {
    return
  }
  Write-Step "Using docker-compose.yml with docker-compose.$Variant.yml (saved as COMPOSE_FILE in .env)."
  $separator = [System.IO.Path]::PathSeparator
  Set-EnvValue $Path "COMPOSE_FILE" "docker-compose.yml${separator}docker-compose.$Variant.yml"
}

function Prepare-Env {
  $envFile = Join-Path $ProjectDir ".env"
  if (Test-Path $envFile) {
    Write-Step "Using existing .env. Existing secrets were not changed."
    if (-not [string]::IsNullOrEmpty((Get-EnvValue $envFile "LOCAL_FRONTEND_PORT"))) {
      Select-ComposeFiles $envFile "traefik"
    } else {
      Select-ComposeFiles $envFile "build"
    }
    return
  }

  Write-Step "Creating .env with generated local secrets."
  Copy-Item (Join-Path $ProjectDir ".env.example") $envFile

  $postgresPassword = New-HexSecret 24
  $jwtSecret = New-HexSecret 32
  $dataKey = New-Base64Secret 32
  $altchaSecret = New-HexSecret 32
  $altchaKey = New-HexSecret 32
  $publicHost = $HostName
  $variant = "traefik"
  if ([string]::IsNullOrWhiteSpace($publicHost) -or ($publicHost -eq "_")) {
    $publicHost = "pantrypulse.gramzon.no"
    $variant = "build"
  }

  Set-EnvValue $envFile "APP_MODE" "production"
  Set-EnvValue $envFile "POSTGRES_PASSWORD" $postgresPassword
  Set-EnvValue $envFile "DATABASE_URL" "postgres://pantrypulse:$postgresPassword@postgres:5432/pantrypulse"
  Set-EnvValue $envFile "JWT_SECRET" $jwtSecret
  Set-EnvValue $envFile "DATA_ENCRYPTION_KEY" $dataKey
  Set-EnvValue $envFile "ALTCHA_HMAC_SECRET" $altchaSecret
  Set-EnvValue $envFile "ALTCHA_HMAC_KEY_SECRET" $altchaKey
  Set-EnvValue $envFile "ALLOW_PUBLIC_REGISTRATION" "false"
  Set-EnvValue $envFile "REGISTRATION_MODE" "first_user_then_invite"
  Set-EnvValue $envFile "PANTRYPULSE_BIND" "127.0.0.1"
  Set-EnvValue $envFile "PANTRYPULSE_HTTP_PORT" "3000"
  Set-EnvValue $envFile "PANTRYPULSE_HTTPS_PORT" "3443"
  Set-EnvValue $envFile "NGINX_SERVER_NAME" $publicHost
  Set-EnvValue $envFile "TRAEFIK_HOST" $publicHost
  Set-EnvValue $envFile "TRAEFIK_CERTRESOLVER" "letsencrypt"
  Select-ComposeFiles $envFile $variant

  Write-Warn "Back up $envFile and DATA_ENCRYPTION_KEY. Losing DATA_ENCRYPTION_KEY makes encrypted data unrecoverable."
}

function Invoke-Compose {
  param([string[]]$Arguments)
  Invoke-Checked "docker" (@("compose") + $Arguments)
}

function Deploy-Stack {
  Write-Step "Building and starting Docker Compose stack."
  Push-Location $ProjectDir
  try {
    Invoke-Compose @("build")
    Invoke-Compose @("up", "--build", "-d")
    Invoke-Compose @("ps")
  } finally {
    Pop-Location
  }
}

# The address the frontend is published on, whichever variable set it.
function Get-LocalUrl {
  Push-Location $ProjectDir
  try {
    $published = & docker compose port frontend 80 2>$null | Select-Object -First 1
  } finally {
    Pop-Location
  }
  $port = "3000"
  if ($published -match ":(\d+)$") {
    $port = $Matches[1]
  }
  return "http://127.0.0.1:$port"
}

function Check-Health {
  $url = Get-LocalUrl
  Write-Step "Checking backend API proxy and frontend health at $url."
  if (-not (Test-Command curl.exe)) {
    Write-Warn "curl.exe is unavailable; skipping HTTP health checks."
    return
  }

  for ($i = 0; $i -lt 30; $i++) {
    & curl.exe -fsS "$url/api/health/live" *> $null
    if ($LASTEXITCODE -eq 0) {
      break
    }
    Start-Sleep -Seconds 2
  }

  & curl.exe -fsS "$url/api/health/live" *> $null
  if ($LASTEXITCODE -ne 0) {
    Write-Warn "Backend API proxy health check failed."
  }

  & curl.exe -fsS "$url/" *> $null
  if ($LASTEXITCODE -ne 0) {
    Write-Warn "Frontend HTTP check failed."
  }
}

Ensure-Git
Ensure-Docker
Wait-Docker
Prepare-Project
Prepare-Env
Ensure-TraefikNetwork
Deploy-Stack
Check-Health

Write-Step "PantryPulse deploy finished."
$localUrl = Get-LocalUrl
Write-Host "Frontend: $localUrl"
Write-Host "API:      $localUrl/api"
