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
cmake --build build --target zehin tst_updates --parallel 4
ctest --test-dir build -R '^updates$' --output-on-failure
