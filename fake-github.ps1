param([string]$Setup, [string]$Version)
# A certificate this machine trusts, so the unchanged program accepts the stand-in.
$openssl = 'C:\Program Files\Git\usr\bin\openssl.exe'
& $openssl req -x509 -newkey rsa:2048 -nodes -keyout key.pem -out cert.pem -days 2 -subj '/CN=api.github.com' -addext 'subjectAltName=DNS:api.github.com,DNS:github.com' 2>$null
Import-Certificate cert.pem -CertStoreLocation Cert:\LocalMachine\Root | Out-Null
Start-Process python -ArgumentList '-I', 'server.py', "`"$Setup`"", $Version, 'mode.txt' -RedirectStandardError server.log -WindowStyle Hidden
Add-Content "$env:SystemRoot\System32\drivers\etc\hosts" "`n127.0.0.1 api.github.com`n127.0.0.1 github.com"
Clear-DnsClientCache
Start-Sleep 3
"CURL " + (& "$env:SystemRoot\System32\curl.exe" --silent --show-error --fail --location --proto '=https' https://api.github.com/repos/SymbianDevAhmed/GearDot/releases/latest 2>&1)
