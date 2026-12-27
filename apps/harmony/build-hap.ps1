param(
    [ValidateSet("default", "oniro")]
    [string]$Product = "oniro",
    [switch]$Sign,
    [string]$Server = "",
    [string]$DevEcoHome = "C:\Program Files\Huawei\DevEco Studio"
)

$ErrorActionPreference = "Stop"
$harmonyDir = $PSScriptRoot
$repoDir = [IO.Path]::GetFullPath((Join-Path $harmonyDir "../.."))
$contract = Join-Path $repoDir "platform/contract/generated/types/contract.ts"
$appDir = Join-Path $harmonyDir "app"
$etsDir = Join-Path $appDir "entry\src\main\ets"

if ($Server -ne "") {
    $escaped = $Server.Trim().TrimEnd('/').Replace("'", "\'")
    $cfg = "// Server address bound into the app at build time (`build-hap.ps1 -Server <url>`).`nexport const SERVER_URL: string = '$escaped';`n"
    $utf8NoBom = New-Object System.Text.UTF8Encoding $false
    [IO.File]::WriteAllText((Join-Path $etsDir "ServerConfig.ets"), $cfg, $utf8NoBom)
}

# Sync source rings into entry/src/main/ets (git-ignored) so ArkTS sees real in-module paths.
foreach ($dir in @("contract", "core", "ports", "surfaces", "adapters")) {
    $src = Join-Path $harmonyDir $dir
    $dst = Join-Path $etsDir $dir
    robocopy $src $dst *.ets *.ts /S /MIR /XD cpp test /NFL /NDL /NJH /NJS | Out-Null
    if ($LASTEXITCODE -ge 8) { throw "robocopy failed for $dir (exit $LASTEXITCODE)" }
}
# The HAP can be assembled with a prebuilt core. Stage the contract from this checkout even
# when build-core.sh did not run here or left an older local contract copy behind.
Copy-Item -LiteralPath $contract -Destination (Join-Path $etsDir "contract/contract.ts") -Force
$LASTEXITCODE = 0

$env:DEVECO_SDK_HOME = "$DevEcoHome\sdk"
$env:JAVA_HOME = "$DevEcoHome\jbr"
$env:PATH = "$DevEcoHome\jbr\bin;$DevEcoHome\tools\node;$DevEcoHome\tools\ohpm\bin;$DevEcoHome\tools\hvigor\bin;$DevEcoHome\sdk\default\openharmony\toolchains;$env:PATH"

if ($Product -eq "oniro") {
    $ohosRoot = if ($env:OHOS_BASE_SDK_HOME) { $env:OHOS_BASE_SDK_HOME } else { "$env:USERPROFILE\ohos-sdk" }
    $link24 = Join-Path $ohosRoot "24"
    if (-not (Test-Path $link24)) {
        New-Item -ItemType Directory -Force -Path $ohosRoot | Out-Null
        cmd /c mklink /J "`"$link24`"" "`"$DevEcoHome\sdk\default\openharmony`"" | Out-Null
    }
    $env:OHOS_BASE_SDK_HOME = $ohosRoot
}

Push-Location (Join-Path $appDir "entry")
try {
    ohpm install
    if ($LASTEXITCODE -ne 0) { throw "ohpm install failed" }
} finally {
    Pop-Location
}

Push-Location $appDir
try {
    hvigorw assembleHap -p "product=$Product" --no-daemon
    if ($LASTEXITCODE -ne 0) { throw "hvigorw assembleHap failed" }
} finally {
    Pop-Location
}

$unsignedHap = Join-Path $appDir "entry\build\$Product\outputs\$Product\entry-$Product-unsigned.hap"
if (-not (Test-Path $unsignedHap)) {
    throw "Expected HAP not found: $unsignedHap"
}

if ($Sign) {
    if ($Product -ne "oniro") {
        throw "-Sign offline signing is only for the OpenHarmony 'oniro' product."
    }
    $lib = "$DevEcoHome\sdk\default\openharmony\toolchains\lib"
    $java = "$DevEcoHome\jbr\bin\java.exe"
    $jar = "$lib\hap-sign-tool.jar"
    $p12 = "$lib\OpenHarmony.p12"
    $pem = "$lib\OpenHarmonyProfileRelease.pem"
    $signDir = Join-Path $appDir "signing"
    New-Item -ItemType Directory -Force -Path $signDir | Out-Null

    $profileP7b = Join-Path $signDir "oniro-profile.p7b"
    if (-not (Test-Path $profileP7b)) {
        $pemText = Get-Content $pem -Raw
        $parts = $pemText -split "-----END CERTIFICATE-----"
        $leafCert = $parts[2].Trim() + "`n-----END CERTIFICATE-----`n"
        $tpl = Get-Content "$lib\UnsgnedReleasedProfileTemplate.json" -Raw | ConvertFrom-Json
        $tpl.'bundle-info'.'bundle-name' = "watch.streams.app"
        $tpl.'bundle-info'.'distribution-certificate' = $leafCert
        $tpl.'bundle-info'.apl = "normal"
        $tpl.'bundle-info'.'app-feature' = "hos_normal_app"
        $profileJson = Join-Path $signDir "oniro-profile.json"
        $tpl | ConvertTo-Json -Depth 10 | Set-Content -Path $profileJson -Encoding UTF8
        & $java -jar $jar sign-profile `
            -mode localSign `
            -keyAlias "openharmony application profile release" `
            -keyPwd 123456 `
            -profileCertFile $pem `
            -inFile $profileJson `
            -signAlg SHA256withECDSA `
            -keystoreFile $p12 `
            -keystorePwd 123456 `
            -outFile $profileP7b
        if ($LASTEXITCODE -ne 0) { throw "sign-profile failed" }
    }

    $signedHap = Join-Path $appDir "entry\build\$Product\outputs\$Product\entry-$Product-signed.hap"
    & $java -jar $jar sign-app `
        -mode localSign `
        -keyAlias "openharmony application profile release" `
        -keyPwd 123456 `
        -appCertFile $pem `
        -profileFile $profileP7b `
        -inFile $unsignedHap `
        -signAlg SHA256withECDSA `
        -keystoreFile $p12 `
        -keystorePwd 123456 `
        -outFile $signedHap
    if ($LASTEXITCODE -ne 0) { throw "sign-app failed" }
    Write-Output "Signed HAP: $signedHap"
} else {
    Write-Output "Unsigned HAP: $unsignedHap"
}
