param(
    [Parameter(Mandatory = $true)]
    [string]$FilePath
)

$ErrorActionPreference = 'Stop'

if (-not (Test-Path -LiteralPath $FilePath)) {
    Write-Error "Signing target does not exist: $FilePath"
    exit 1
}

$certPath = $env:WINDOWS_SIGN_CERT_PATH
$thumbprint = $env:WINDOWS_SIGN_THUMBPRINT
$timestampUrl = if ($env:WINDOWS_SIGN_TIMESTAMP_URL) {
    $env:WINDOWS_SIGN_TIMESTAMP_URL
} else {
    'http://timestamp.digicert.com'
}

if ([string]::IsNullOrWhiteSpace($certPath) -and [string]::IsNullOrWhiteSpace($thumbprint)) {
    Write-Host "[sign-windows] Skipping Authenticode signing (WINDOWS_SIGN_CERT_PATH / WINDOWS_SIGN_THUMBPRINT unset): $FilePath"
    exit 0
}

$signtool = Get-Command signtool.exe -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source
if (-not $signtool) {
    $kitRoot = "${env:ProgramFiles(x86)}\Windows Kits\10\bin"
    if (Test-Path $kitRoot) {
        $signtool = Get-ChildItem -Path $kitRoot -Recurse -Filter signtool.exe -ErrorAction SilentlyContinue |
            Where-Object { $_.FullName -match '\\x64\\signtool\.exe$' } |
            Sort-Object FullName -Descending |
            Select-Object -First 1 -ExpandProperty FullName
    }
}

if (-not $signtool) {
    Write-Error 'signtool.exe not found in PATH or Windows 10/11 SDK.'
    exit 1
}

$argsList = @(
    'sign',
    '/fd', 'SHA256',
    '/tr', $timestampUrl,
    '/td', 'SHA256'
)

if (-not [string]::IsNullOrWhiteSpace($certPath)) {
    $argsList += @('/f', $certPath)
    if (-not [string]::IsNullOrWhiteSpace($env:WINDOWS_SIGN_CERT_PASSWORD)) {
        $argsList += @('/p', $env:WINDOWS_SIGN_CERT_PASSWORD)
    }
} else {
    $argsList += @('/sha1', $thumbprint)
}

$argsList += $FilePath

& $signtool @argsList
if ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
}
