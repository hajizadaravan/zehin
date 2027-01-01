# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Run with PowerShell 7 in an x64 Visual Studio developer environment.
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Set-Location "$PSScriptRoot\..\.."
$qt = (Get-Item (Get-Command windeployqt.exe).Source).Directory.Parent.FullName
$ssl = "$env:ProgramFiles\OpenSSL"
if (!(Test-Path "$ssl\include\openssl\evp.h") -or !(Test-Path "$ssl\bin\libcrypto-3-x64.dll")) {
    vcpkg install openssl:x64-windows
    $ssl = "$env:VCPKG_INSTALLATION_ROOT\installed\x64-windows"
}
$env:Path = "$ssl\bin;$env:Path"
cmake -G Ninja -B build -DCMAKE_BUILD_TYPE=Release "-DCMAKE_PREFIX_PATH=$qt" "-DOPENSSL_ROOT_DIR=$ssl"
cmake --build build --target zehin tst_updates tst_note tst_session --parallel 4
# Without a console Qt sends test results to the debugger.
$env:QT_FORCE_STDERR_LOGGING = '1'
ctest --test-dir build -R '^(updates|note|session)$' --output-on-failure
cargo test --locked --release --target-dir build\cargo -p zehin-core -p zehin-ffi

$package = "$PWD\build\package"
New-Item -ItemType Directory -Force "$package\licenses" | Out-Null
Copy-Item build\zehin.exe $package
Copy-Item "$ssl\bin\libcrypto-3-x64.dll" $package
Copy-Item "$env:VCToolsRedistDir\x64\Microsoft.VC143.CRT\*.dll" $package
windeployqt --release --no-compiler-runtime --no-translations --qmldir ui "$package\zehin.exe"
Copy-Item LICENSE,app\crates.txt,ui\fonts\*-OFL.txt,packaging\windows\libraries.txt "$package\licenses"
Copy-Item packaging\windows\licenses\*.txt "$package\licenses"
if (!(Test-Path "$package\tls\qschannelbackend.dll")) { throw 'Windows TLS plugin missing' }

# The installer and the executable must agree on the full release number.
function Read-ZehinVersion($path) {
    $result = Start-Process $path -ArgumentList '--version' -Wait -PassThru -RedirectStandardOutput build\version.txt
    $line = (Get-Content build\version.txt -Raw).Trim()
    if ($result.ExitCode -ne 0 -or $line -notmatch '^zehin (\d+\.\d+\.\d+\.\d+(-alpha|-beta)?)$') {
        throw "Invalid Zehin version $line"
    }
    return $Matches[1]
}
$version = Read-ZehinVersion "$package\zehin.exe"
& "$([Environment]::GetFolderPath('ProgramFilesX86'))\Inno Setup 6\ISCC.exe" "/DAppVersion=$version" packaging\windows\zehin.iss

# Only the disposable Windows runner may install and open the new version.
if ($env:GITHUB_ACTIONS -ne 'true') { return }

# Exercise the installed copy without Qt or OpenSSL developer tools on PATH.
$env:Path = "$env:SystemRoot\system32;$env:SystemRoot"
$setup = Start-Process build\zehin-windows-x86_64.exe -ArgumentList '/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART' -Wait -PassThru
if ($setup.ExitCode -ne 0) { throw "Setup failed with exit code $($setup.ExitCode)" }
$app = Get-ItemPropertyValue 'HKCU:\Software\Zehin\Installer' Executable
if ((Read-ZehinVersion $app) -ne $version) { throw 'Installed version mismatch' }
$window = Start-Process $app -PassThru -RedirectStandardError build\launch.log
try {
    for ($i = 0; $i -lt 30 -and !$window.HasExited; $i++) {
        Start-Sleep -Milliseconds 500
        $window.Refresh()
        if ($window.MainWindowHandle -ne 0) { break }
    }
    Get-Content build\launch.log
    if ($window.HasExited -or $window.MainWindowHandle -eq 0) { throw 'Zehin did not open a window' }
    Write-Host "Zehin $version opened successfully."
} finally {
    if (!$window.HasExited) { $null = $window.CloseMainWindow() }
}
