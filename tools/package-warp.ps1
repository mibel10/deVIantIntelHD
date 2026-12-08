$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
$dist = Join-Path $PWD 'warp-package'
if (Test-Path $dist) { Remove-Item $dist -Recurse -Force }
New-Item -Type Directory $dist | Out-Null
New-Item -Type Directory (Join-Path $dist 'Licenses') | Out-Null
$packages = @(
    @{ Name='microsoft.direct3d.warp'; Version='1.0.23'; Folder='WARP'; Files=@('d3d10warp.dll');
       SHA='700769c2beeea43561f0a0e4337532fbd712be37db8a005ab72f17823f34f3f5' },
    @{ Name='microsoft.direct3d.d3d12'; Version='1.621.0'; Folder='D3D12'; Files=@('D3D12Core.dll','d3d12SDKLayers.dll');
       SHA='560fb6b1904812529fb505a71840674ec1f34bbe48fba47729170370cdaf0141' }
)
$tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("victory-nuget-" + [Guid]::NewGuid())
New-Item -Type Directory $tmp | Out-Null
try {
    foreach ($p in $packages) {
        $zip = Join-Path $tmp "$($p.Name).zip"
        $out = Join-Path $tmp $p.Name
        $uri = "https://api.nuget.org/v3-flatcontainer/$($p.Name)/$($p.Version)/$($p.Name).$($p.Version).nupkg"
        Invoke-WebRequest -Uri $uri -OutFile $zip -MaximumRetryCount 3 -RetryIntervalSec 2
        if ((Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash -ne $p.SHA) {
            throw "Package SHA-256 changed for $($p.Name) $($p.Version). Refusing to extract."
        }
        Expand-Archive -LiteralPath $zip -DestinationPath $out
        $dir = Join-Path $dist $p.Folder
        New-Item -Type Directory $dir | Out-Null
        foreach ($dll in $p.Files) {
            $path = Join-Path $out "build/native/bin/x64/$dll"
            Copy-Item -LiteralPath $path -Destination $dir
            $v = (Get-Item -LiteralPath $path).VersionInfo.FileVersion
            "$dll file_version=$v package=$($p.Name)/$($p.Version)" | Add-Content (Join-Path $dist 'runtime-versions.txt')
        }
        $legal = Join-Path $dist "Licenses/$($p.Folder)"
        New-Item -Type Directory $legal | Out-Null
        Copy-Item -LiteralPath (Join-Path $out 'LICENSE.txt'), (Join-Path $out 'distributable files.txt') -Destination $legal
    }
    Copy-Item build-bin/victory.exe,build-bin/victory-warp.exe,docs/warp-windows.md,LICENSE -Destination $dist
    Copy-Item -LiteralPath 'Iniciar-WARP.cmd' -Destination (Join-Path $dist 'Iniciar-WARP.bat')
    "source_commit=$env:GITHUB_SHA`nsource=https://github.com/${env:GITHUB_REPOSITORY}/tree/$env:GITHUB_SHA" |
        Set-Content (Join-Path $dist 'SOURCE.txt')
} finally {
    Remove-Item -LiteralPath $tmp -Recurse -Force
}
