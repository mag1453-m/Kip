param([switch]$Publish, [string]$BinaryPath)
$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
if($Publish){
    if($BinaryPath){throw 'Publish builds from the checked out source. Omit -BinaryPath.'}
    $status=git status --porcelain
    if($LASTEXITCODE -or $status){throw 'Publish from a clean checkout.'}
    $head=git rev-parse HEAD
    $ref=git ls-remote https://github.com/mag1453-m/Kip.git refs/heads/main
    if($LASTEXITCODE -or !$head -or !$ref -or ($ref -split '\s+')[0] -ne $head){throw 'The checked out commit must match upstream main.'}
}
$version=([regex]::Match((Get-Content Cargo.toml -Raw),'(?m)^version\s*=\s*"([0-9]+\.[0-9]+\.[0-9]+)"')).Groups[1].Value
if(!$version){throw 'Invalid package version'}
$dir=Join-Path $PSScriptRoot "../signed-$version"
$null=New-Item -Path $dir -ItemType Directory -Force
$binary=Join-Path $dir 'Kip.exe'
if(!$BinaryPath){
    cargo build --release --locked
    if($LASTEXITCODE){throw 'Release build failed'}
    $BinaryPath = Join-Path (cargo metadata --format-version 1 --no-deps | ConvertFrom-Json).target_directory 'release/Kip.exe'
}
Copy-Item -LiteralPath $BinaryPath -Destination $binary -Force
$bytes=[IO.File]::ReadAllBytes($binary)
if([Text.Encoding]::ASCII.GetString($bytes) -match 'C:\\Users\\'){throw 'check paths'}
$key=[Security.Cryptography.CngKey]::Open('Kip.Release.Signing.2026')
$rsa=[Security.Cryptography.RSACng]::new($key)
if([Convert]::ToBase64String($key.Export([Security.Cryptography.CngKeyBlobFormat]::GenericPublicBlob)) -ne [Convert]::ToBase64String([IO.File]::ReadAllBytes("$PSScriptRoot/src/release.pub"))){throw 'Signing key mismatch'}
$sha=[Security.Cryptography.SHA256]::Create()
[byte[]]$msg=$sha.ComputeHash($bytes)+[Text.Encoding]::ASCII.GetBytes($version)
$alg=[Security.Cryptography.HashAlgorithmName]::SHA256
$pad=[Security.Cryptography.RSASignaturePadding]::Pkcs1
[byte[]]$sig=$rsa.SignData($msg,$alg,$pad)
if(!$rsa.VerifyData($msg,$sig,$alg,$pad)){throw 'Invalid signature'}
$manifest=Join-Path $dir "Kip.release"
[IO.File]::WriteAllBytes($manifest,([byte[]]($sig+$msg)))
$zip=Join-Path $dir "Kip-$version-Windows.zip"
Compress-Archive -LiteralPath $binary -DestinationPath $zip -Force
Get-FileHash $binary | Select-Object -ExpandProperty Hash
if(!$Publish){return}
$env:GCM_INTERACTIVE="never";$env:GIT_TERMINAL_PROMPT="0"
$pair = "protocol=https`nhost=github.com`nusername=mag1453-m`n`n" | git credential fill | Where-Object { $_.StartsWith("password=") }
if(!$pair){throw "GitHub login unavailable"}
$headers=@{Authorization=("Bearer "+$pair.Substring(9));Accept="application/vnd.github+json";"User-Agent"="Kip-Release"}
$account=(Invoke-RestMethod -Headers $headers -Uri 'https://api.github.com/user').login
if($account -ne 'mag1453-m'){throw 'account mismatch'}
$repo='Kip'
$api="https://api.github.com/repos/$account/$repo"

$payload=@{tag_name="v$version";target_commitish=$head;name="Kip $version";draft=$true;body="Windows x64. Download Kip.exe or extract the ZIP. Kip.release contains the signed SHA-256 digest and version for the built-in updater."}|ConvertTo-Json
$release=Invoke-RestMethod -Method Post -Uri "$api/releases" -Headers $headers -Body $payload -ContentType 'application/json'
foreach($file in @($manifest,$binary,$zip)){
$name=[IO.Path]::GetFileName($file)
$url="https://uploads.github.com/repos/$account/$repo/releases/$($release.id)/assets?name=$name"
$asset=Invoke-RestMethod -Uri $url -Method Post -InFile $file -ContentType "application/octet-stream" -Headers $headers
if($asset.size -ne (Get-Item $file).Length -or $asset.state -ne 'uploaded'){throw 'Asset upload failed'}
if(!$asset.digest -or $asset.digest -ne ("sha256:"+(Get-FileHash $file).Hash)){throw 'Release asset mismatch'}
}
$live=Invoke-RestMethod -Uri "$api/releases/$($release.id)" -Method Patch -Body '{"draft":false,"make_latest":"true"}' -Headers $headers -ContentType 'application/json'
$live.html_url

