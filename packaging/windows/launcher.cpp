// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Every version has its own folder, so that an update never touches files that an
// open window still uses. This small program stays in one place and opens the
// version Setup installed last. Shortcuts and pinned icons lead here.
#include <windows.h>
#include <string>

int WINAPI wWinMain(HINSTANCE, HINSTANCE, PWSTR arguments, int)
{
    wchar_t path[MAX_PATH * 4] = {};
    DWORD size = sizeof path;
    STARTUPINFOW start{sizeof start};
    PROCESS_INFORMATION opened{};
    if (RegGetValueW(HKEY_CURRENT_USER, L"Software\\Zehin\\Installer", L"Executable", RRF_RT_REG_SZ,
                     nullptr, path, &size) == ERROR_SUCCESS)
    {
        auto command = L'"' + std::wstring(path) + L"\" " + arguments;
        if (CreateProcessW(path, command.data(), nullptr, nullptr, FALSE, 0, nullptr, nullptr, &start, &opened))
        {
            AllowSetForegroundWindow(opened.dwProcessId);
            CloseHandle(opened.hThread);
            CloseHandle(opened.hProcess);
            return 0;
        }
    }
    MessageBoxW(nullptr, L"Zehin could not be opened. Run Setup again to repair it. Your notes are safe.",
                L"Zehin", MB_OK | MB_ICONERROR);
    return 1;
}
