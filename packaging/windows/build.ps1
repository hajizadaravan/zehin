# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Run with PowerShell 7 in an x64 Visual Studio developer environment.
# -Test runs the tests, otherwise the script makes the installer.
param([switch]$Test)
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
if ($Test) {
    if ($env:GITHUB_ACTIONS -ne 'true') { throw 'The tests delete the Zehin settings of this account. They run on GitHub.' }
    cmake --build build --parallel 4
    # Without a console Qt sends test results to the debugger.
    $env:QT_FORCE_STDERR_LOGGING = '1'
    $env:QT_QPA_FONTDIR = "$env:SystemRoot\Fonts"
    # Show every failure, not only the first one.
    $PSNativeCommandUseErrorActionPreference = $false
    $failed = @()
    # An account has one settings folder, so each test starts with it empty.
    foreach ($name in (ctest --test-dir build --show-only=json-v1 | ConvertFrom-Json).tests.name) {
        Remove-Item -Recurse -Force -ErrorAction Ignore "$env:LOCALAPPDATA\zehin", "$env:LOCALAPPDATA\State\zehin"
        ctest --test-dir build -R "^$name`$" --timeout 120 --output-on-failure
        if ($LASTEXITCODE) { $failed += $name }
    }
    cargo test --locked --release --no-fail-fast --target-dir build\cargo --workspace
    if ($LASTEXITCODE) { $failed += 'cargo' }
    if ($failed) { throw "Failed: $failed" }
    return
}
cmake -B build "-DZEHIN_REPORTS=$((Get-Content packaging\reports.txt -Raw).Trim())"
cmake --build build --target zehin launcher --parallel 4

# A console subsystem executable for hook stdin, stdout and exit status.
cargo build --locked --release --target-dir build\cargo -p zehin-agent --bin zehin-agent
$package = "$PWD\build\package"
New-Item -ItemType Directory -Force "$package\licenses" | Out-Null
Copy-Item build\zehin.exe $package
Copy-Item "$ssl\bin\libcrypto-3-x64.dll" $package
Copy-Item "$env:VCToolsRedistDir\x64\Microsoft.VC143.CRT\*.dll" $package
windeployqt --release --no-compiler-runtime --no-translations --qmldir ui "$package\zehin.exe"
Copy-Item LICENSE,app\crates.txt,app\licenses\math.txt,ui\fonts\*-OFL.txt,packaging\windows\libraries.txt "$package\licenses"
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

# The shortcut shows the icon inside the executable.
Add-Type -Namespace Zehin -Name Shell -MemberDefinition @'
[DllImport("shell32.dll", CharSet = CharSet.Unicode)]
public static extern uint ExtractIconExW(string file, int index, System.IntPtr[] large, System.IntPtr[] small, uint count);
'@
if ([Zehin.Shell]::ExtractIconExW("$package\zehin.exe", -1, $null, $null, 0) -eq 0) { throw 'zehin.exe has no icon' }
$info = (Get-Item "$package\zehin.exe").VersionInfo
if ($info.ProductName -ne 'Zehin' -or $info.ProductVersion -ne $version) { throw "Wrong file details: $($info.ProductName) $($info.ProductVersion)" }
& "$([Environment]::GetFolderPath('ProgramFilesX86'))\Inno Setup 6\ISCC.exe" "/DAppVersion=$version" packaging\windows\zehin.iss

# Only the disposable Windows runner may install and open the new version.
if ($env:GITHUB_ACTIONS -ne 'true') { return }

# Exercise the installed copy without Qt or OpenSSL developer tools on PATH.
$env:Path = "$env:SystemRoot\system32;$env:SystemRoot"
function Install([string[]]$more = @()) {
    $setup = Start-Process build\zehin-windows-x86_64.exe -ArgumentList (@('/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART') + $more) -Wait -PassThru
    if ($setup.ExitCode -ne 0) { throw "Setup failed with exit code $($setup.ExitCode)" }
}
Install
$app = Get-ItemPropertyValue 'HKCU:\Software\Zehin\Installer' Executable
if ((Read-ZehinVersion $app) -ne $version) { throw 'Installed version mismatch' }
$notes = (New-Item -ItemType Directory "$env:RUNNER_TEMP\Qeydlər və şəkillər").FullName
$window = Start-Process $app -ArgumentList "`"$notes`"" -PassThru -RedirectStandardError build\launch.log
try {
    for ($i = 0; $i -lt 30 -and !$window.HasExited; $i++) {
        Start-Sleep -Milliseconds 500
        $window.Refresh()
        if ($window.MainWindowHandle -ne 0) { break }
    }
    Get-Content build\launch.log
    if ($window.HasExited -or $window.MainWindowHandle -eq 0) { throw 'Zehin did not open a window' }

    # Write a note the way a person does and look for it on the disk.
    Start-Sleep 2
    $keys = New-Object -ComObject WScript.Shell
    if (!$keys.AppActivate($window.Id)) { throw 'Cannot give the keyboard to Zehin' }
    $keys.SendKeys('^n')
    Start-Sleep 1
    $keys.SendKeys('Windows check{ENTER}')
    Start-Sleep 1
    $keys.SendKeys('Typed on Windows')
    Start-Sleep 3
    $window.Refresh()
    if (!$window.Responding) { throw 'Zehin stopped responding' }
    Get-ChildItem $notes -Filter *.md | ForEach-Object { "$($_.Name): $(Get-Content $_ -Raw)" }
    if (!(Select-String -Path "$notes\Windows check.md" -Pattern 'Typed on Windows' -Quiet)) { throw 'The note was not saved' }
    if (!$window.CloseMainWindow() -or !$window.WaitForExit(10000)) { throw 'Zehin did not close' }
    Write-Host "Zehin $version saved a note and closed."

    # Other versions are there, and one of them is open.
    $root = Split-Path (Split-Path $app)
    $launcher = "$root\zehin.exe"
    $env:ZEHIN_FOLDER = $notes
    $env:ZEHIN_STATE = "$root\command-test"
    $reply = & "$root\bin\zehin.exe" find 'Typed on Windows'
    if ($LASTEXITCODE -or !($reply -match 'Typed on Windows')) { throw 'Console search failed' }
    Remove-Item Env:ZEHIN_FOLDER, Env:ZEHIN_STATE
    foreach ($other in '0.1.2701.1-alpha', '0.1.2701.2-alpha', '0.1.2701.3-alpha') { Copy-Item -Recurse (Split-Path $app) "$root\$other" }
    # Notes that someone keeps next to a version are not Setup's to remove.
    New-Item -ItemType Directory "$root\0.1.2701.3-alpha\My notes" | Out-Null
    Set-Content "$root\0.1.2701.3-alpha\My notes\Mine.md" 'Mine'
    $window = Start-Process "$root\0.1.2701.2-alpha\zehin.exe" -ArgumentList "`"$notes`"" -PassThru
    Start-Sleep 4
    $desktop = [Environment]::GetFolderPath('DesktopDirectory')
    $icon = "$desktop\Zehin.lnk"
    $menu = 'HKCU:\Software\Classes\Directory\shell\Zehin'
    function Check-Options([bool]$selected) {
        if ((Test-Path $icon) -ne $selected) { throw 'Unexpected desktop icon state' }
        if ((Test-Path $menu) -ne $selected) { throw 'Unexpected folder menu state' }
        if (!$selected) { return }
        if ($shell.CreateShortcut($icon).TargetPath -ne $launcher) { throw 'Wrong desktop shortcut target' }
        if ((Get-Item "$menu\command").GetValue('') -ne "`"$launcher`" `"%1`"") { throw 'Wrong folder command' }
        if ((Get-Item $menu).GetValue('Icon') -ne "`"$launcher`"") { throw 'Wrong folder icon' }
    }
    # A shortcut that someone made from an older version.
    $shell = New-Object -ComObject WScript.Shell
    $shortcut = $shell.CreateShortcut("$desktop\My Zehin.lnk")
    $shortcut.TargetPath = "$root\0.1.2701.1-alpha\zehin.exe"
    $shortcut.Save()
    # Before the two options existed the installer recorded no tasks.
    Check-Options $false
    $uninstall = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Zehin_is1'
    Remove-ItemProperty $uninstall -Name 'Inno Setup: Selected Tasks','Inno Setup: Deselected Tasks' -ErrorAction Ignore
    Set-ItemProperty 'HKCU:\Software\Zehin\Installer' Executable "$root\0.1.2701.2-alpha\zehin.exe"
    # An update from inside Zehin keeps the open window and its files.
    Install '/NOCLOSEAPPLICATIONS'
    Check-Options $false
    $window.Refresh()
    if ($window.HasExited -or !$window.Responding) { throw 'The update closed an open window' }
    if (Test-Path "$root\0.1.2701.1-alpha") { throw 'An unused version was left behind' }
    if (!(Test-Path "$root\0.1.2701.2-alpha\qml")) { throw 'The update removed files of an open version' }
    if ($shell.CreateShortcut($shortcut.FullName).TargetPath -ne $launcher) { throw 'The shortcut was left behind' }
    # Running Setup by hand closes it, so that two versions are never open.
    $keys.AppActivate($window.Id) | Out-Null
    $keys.SendKeys('^n'); Start-Sleep 1
    $keys.SendKeys('Before setup{ENTER}'); Start-Sleep 1
    $keys.SendKeys('Kept by Setup')
    Install
    if (!$window.WaitForExit(1000)) { throw 'Setup left the old version open' }
    if (!(Select-String -Path "$notes\Before setup.md" -Pattern 'Kept by Setup' -Quiet)) { throw 'Setup lost writing' }
    if (Test-Path "$root\0.1.2701.2-alpha") { throw 'The closed version was left behind' }
    if (!(Test-Path "$root\0.1.2701.3-alpha\My notes\Mine.md")) { throw 'Setup removed notes' }
    # A second Setup at the same time gives way.
    $silent = '/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART'
    $first = Start-Process build\zehin-windows-x86_64.exe -ArgumentList $silent -PassThru
    $null = $first.Handle
    Start-Sleep 2
    $second = Start-Process build\zehin-windows-x86_64.exe -ArgumentList $silent -Wait -PassThru
    $first.WaitForExit()
    if ($first.ExitCode -ne 0 -or $second.ExitCode -eq 0) { throw "Two Setups at once: $($first.ExitCode) $($second.ExitCode)" }
    Install '/TASKS=desktopicon,foldermenu'
    Check-Options $true
    Install '/NOCLOSEAPPLICATIONS'
    Check-Options $true
    Start-Process $launcher -ArgumentList "`"$notes`""
    Start-Sleep 4
    $open = @(Get-Process zehin)
    if ($open.Count -ne 1 -or $open[0].Path -ne $app) { throw "The launcher opened: $($open.Path)" }
    $window = $open[0]
    if (!$window.CloseMainWindow() -or !$window.WaitForExit(10000)) { throw 'Zehin did not close' }
    Write-Host 'Setup replaced an open version.'
    # Without Setup's record the launcher finds the version next to it.
    Remove-ItemProperty 'HKCU:\Software\Zehin\Installer' Executable
    Start-Process $launcher -ArgumentList "`"$notes`""
    Start-Sleep 4
    $window = Get-Process zehin | Where-Object Path -eq $app
    if (!$window) { throw 'The launcher needs the record of Setup' }
    if ((Get-ItemPropertyValue 'HKCU:\Software\Zehin\Installer' Executable) -ne $app) { throw 'The record was not repaired' }
    if (!$window.CloseMainWindow() -or !$window.WaitForExit(10000)) { throw 'Zehin did not close' }

    Remove-Item $icon
    Install '/NOCLOSEAPPLICATIONS'
    if ((Test-Path $icon) -or !(Test-Path $menu)) { throw 'Setup changed the desktop or folder menu' }
    Install '/TASKS=desktopicon,foldermenu'
    Check-Options $true
    Install '/MERGETASKS=!desktopicon,!foldermenu'
    Check-Options $false
    Install '/TASKS=desktopicon,foldermenu'
    Check-Options $true
    $removed = Start-Process "$root\unins000.exe" -ArgumentList '/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART' -Wait -PassThru
    if ($removed.ExitCode -ne 0) { throw "Uninstall failed with exit code $($removed.ExitCode)" }
    Check-Options $false
} finally {
    if (!$window.HasExited) { $window.Kill() }
}
