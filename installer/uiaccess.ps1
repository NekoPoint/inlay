# Run by the installer as administrator. `enable` lets the installed inlay.exe draw above the Start
# menu: Windows allows that to a UIAccess program only if it is signed by a trusted certificate.
# The certificate is made here, and its private key is deleted right after signing.
param([ValidateSet('enable', 'disable')][string]$Mode)
$ErrorActionPreference = 'Stop'
# Elevated: load Windows' own modules only, never one planted in the user's Documents.
$env:PSModulePath = "$PSHOME\Modules"
$subject = 'CN=Inlay (this PC)'

Get-ChildItem Cert:\LocalMachine\Root | Where-Object Subject -eq $subject | Remove-Item
if ($Mode -eq 'disable') { return }

$exe = Join-Path $PSScriptRoot 'inlay.exe'
$copy = Join-Path $PSScriptRoot 'inlay.signing.exe'
$cert = $null
$done = $false
try {
    # Same length, so the embedded manifest can be edited in place.
    $latin = [Text.Encoding]::GetEncoding(28591)
    $text = $latin.GetString([IO.File]::ReadAllBytes($exe))
    $off = 'uiAccess="false"'
    if ([regex]::Matches($text, $off).Count -ne 1) { throw "manifest entry not found in $exe" }
    [IO.File]::WriteAllBytes($copy, $latin.GetBytes($text.Replace($off, 'uiAccess="true" ')))

    $cert = New-SelfSignedCertificate -Type CodeSigningCert -Subject $subject `
        -CertStoreLocation Cert:\LocalMachine\My -KeyExportPolicy NonExportable `
        -NotAfter (Get-Date).AddYears(10)
    $store = New-Object Security.Cryptography.X509Certificates.X509Store('Root', 'LocalMachine')
    $store.Open('ReadWrite')
    $store.Add((New-Object Security.Cryptography.X509Certificates.X509Certificate2(, $cert.RawData)))
    $store.Close()

    $signature = Set-AuthenticodeSignature -FilePath $copy -Certificate $cert -HashAlgorithm SHA256
    if ($signature.Status -ne 'Valid') { throw "signing: $($signature.StatusMessage)" }
    Move-Item -Force $copy $exe
    $done = $true
}
finally {
    if ($cert) { Remove-Item "Cert:\LocalMachine\My\$($cert.Thumbprint)" -DeleteKey }
    if (Test-Path $copy) { Remove-Item $copy }
    if (-not $done) {
        Get-ChildItem Cert:\LocalMachine\Root | Where-Object Subject -eq $subject | Remove-Item
    }
}
