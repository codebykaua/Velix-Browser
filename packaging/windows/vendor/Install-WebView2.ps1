$ErrorActionPreference = 'Stop'
try {
    $signature = Get-AuthenticodeSignature -LiteralPath $env:VELIX_WEBVIEW_SETUP
    if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -notmatch 'O=Microsoft Corporation') {
        exit 1
    }
    $process = Start-Process -FilePath $env:VELIX_WEBVIEW_SETUP -ArgumentList @('/silent', '/install') -Wait -PassThru
    exit $process.ExitCode
} catch {
    exit 1
}
