// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Every version has its own folder, so that an update never touches files that an
// open window still uses. This small program stays in one place and opens the
// version Setup installed last. Shortcuts and pinned icons lead here.
#include <windows.h>
#include <shellapi.h>
#include <shlwapi.h>
#include <string>

static constexpr auto key = L"Software\\Zehin\\Installer";

static DWORD run(const std::wstring &path, PCWSTR arguments)
{
    DWORD error = ERROR_SUCCESS;
    // A virus scanner may hold a program for a moment after it was installed.
    for (int i = 0; i < 10; i++)
    {
        STARTUPINFOW start{};
        start.cb = sizeof start;
        PROCESS_INFORMATION opened{};
        auto command = L'"' + path + L"\" " + arguments;
        if (CreateProcessW(path.c_str(), command.data(), nullptr, nullptr, FALSE, 0, nullptr, nullptr, &start, &opened))
        {
            AllowSetForegroundWindow(opened.dwProcessId);
            CloseHandle(opened.hThread);
            CloseHandle(opened.hProcess);
            return ERROR_SUCCESS;
        }
        error = GetLastError();
        if (error != ERROR_SHARING_VIOLATION && error != ERROR_ACCESS_DENIED)
            break;
        Sleep(200);
    }
    // Set to run as administrator, which only the shell can ask for.
    if (error == ERROR_ELEVATION_REQUIRED)
    {
        SHELLEXECUTEINFOW info{};
        info.cbSize = sizeof info;
        info.fMask = SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;
        info.lpFile = path.c_str();
        info.lpParameters = arguments;
        info.nShow = SW_SHOWNORMAL;
        error = ShellExecuteExW(&info) ? ERROR_SUCCESS : GetLastError();
    }
    return error;
}

// The newest version next to this program, for when Setup's record is lost.
static std::wstring newest()
{
    std::wstring folder(32768, 0), name;
    folder.resize(GetModuleFileNameW(nullptr, folder.data(), DWORD(folder.size())));
    folder.resize(folder.rfind(L'\\') + 1);
    WIN32_FIND_DATAW found;
    const auto search = FindFirstFileW((folder + L'*').c_str(), &found);
    if (search == INVALID_HANDLE_VALUE)
        return {};
    do
        if (iswdigit(found.cFileName[0]) && PathFileExistsW((folder + found.cFileName + L"\\zehin.exe").c_str()) &&
            StrCmpLogicalW(found.cFileName, name.c_str()) > 0)
            name = found.cFileName;
    while (FindNextFileW(search, &found));
    FindClose(search);
    return name.empty() ? name : folder + name + L"\\zehin.exe";
}

int WINAPI wWinMain(HINSTANCE, HINSTANCE, PWSTR arguments, int)
{
    wchar_t registered[MAX_PATH * 4] = {};
    DWORD size = sizeof registered;
    RegGetValueW(HKEY_CURRENT_USER, key, L"Executable", RRF_RT_REG_SZ, nullptr, registered, &size);
    std::wstring path = registered;
    if (!PathFileExistsW(path.c_str()))
    {
        // Updates look at the record too, so it is put right.
        if (const auto other = newest(); !other.empty())
        {
            path = other;
            RegSetKeyValueW(HKEY_CURRENT_USER, key, L"Executable", REG_SZ, path.c_str(),
                            DWORD((path.size() + 1) * sizeof(wchar_t)));
        }
    }
    const auto error = path.empty() ? ERROR_FILE_NOT_FOUND : run(path, arguments);
    if (error == ERROR_SUCCESS || error == ERROR_CANCELLED)
        return 0;
    wchar_t reason[512] = {};
    FormatMessageW(FORMAT_MESSAGE_FROM_SYSTEM | FORMAT_MESSAGE_IGNORE_INSERTS, nullptr, error, 0, reason, 512, nullptr);
    const auto text = L"Zehin could not be opened. Run Setup again to repair it. Your notes are safe.\n\n" + path +
                      L"\n" + reason + L"(" + std::to_wstring(error) + L")";
    MessageBoxW(nullptr, text.c_str(), L"Zehin", MB_OK | MB_ICONERROR);
    return 1;
}
