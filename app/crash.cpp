// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "crash.h"
#include "zehin.h"
#include <QDir>
#include <QFile>
#include <QStandardPaths>
#include <atomic>
#include <csignal>
#include <cstdint>
#include <cstdlib>
#include <cstring>
#include <iterator>
#ifdef Q_OS_WIN
#include <qt_windows.h>
#elif __has_include(<execinfo.h>)
#include <dlfcn.h>
#include <execinfo.h>
#include <fcntl.h>
#include <unistd.h>
#define ZEHIN_UNWINDS
#endif

QString Crash::path()
{
    return QStandardPaths::writableLocation(QStandardPaths::GenericStateLocation) + "/zehin/crash";
}

#if defined(Q_OS_WIN) || defined(ZEHIN_UNWINDS)
// From here on the program is broken. Nothing below may allocate memory, and
// every line is written at once, because the next one may fail.
namespace
{
constexpr int depth = 48;
std::atomic_flag recorded = ATOMIC_FLAG_INIT;
#ifdef Q_OS_WIN
wchar_t place[32768];
HANDLE file = INVALID_HANDLE_VALUE;
#else
char place[4096];
int file = -1;
#endif

struct Line
{
    char text[256];
    size_t size = 0;

    Line &add(const char *s, size_t length)
    {
        for (size_t i = 0; i < length && size < sizeof text - 1; ++i)
            text[size++] = s[i];
        return *this;
    }

    Line &add(const char *s) { return add(s, std::strlen(s)); }

    Line &number(uint64_t value, unsigned base, int width = 1)
    {
        char digits[20];
        int count = 0;
        for (; value || count < width; value /= base)
            digits[count++] = "0123456789abcdef"[value % base];
        while (count)
            add(&digits[--count], 1);
        return *this;
    }

    void write()
    {
        text[size++] = '\n';
#ifdef Q_OS_WIN
        DWORD done;
        WriteFile(file, text, DWORD(size), &done, nullptr);
#else
        for (size_t done = 0; done < size;)
        {
            const auto n = ::write(file, text + done, size - done);
            if (n <= 0)
                break;
            done += size_t(n);
        }
#endif
        size = 0;
    }
};

// A record is started once, by the first thing that went wrong.
bool start(Line &error)
{
    if (recorded.test_and_set())
        return false;
#ifdef Q_OS_WIN
    file = CreateFileW(place, GENERIC_WRITE, 0, nullptr, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, nullptr);
    if (file == INVALID_HANDLE_VALUE)
        return false;
#else
    file = open(place, O_WRONLY | O_CREAT | O_TRUNC | O_CLOEXEC, 0600);
    if (file < 0)
        return false;
#endif
    Line().add("Zehin " ZEHIN_VERSION).write();
    error.write();
    return true;
}

#ifdef Q_OS_WIN
// The name of a library without its folder, and the distance from its start.
void frame(DWORD64 address)
{
    HMODULE module = nullptr;
    wchar_t name[MAX_PATH];
    if (!GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                            reinterpret_cast<LPCWSTR>(address), &module))
        return;
    Line line;
    if (module == GetModuleHandleW(nullptr))
        line.add("zehin");
    else
    {
        const DWORD length = GetModuleFileNameW(module, name, MAX_PATH);
        DWORD from = length;
        while (from > 0 && name[from - 1] != L'\\')
            --from;
        for (; from < length; ++from)
        {
            const char c = name[from] < 128 ? char(name[from]) : '_';
            line.add(&c, 1);
        }
    }
    line.add("+").number(address - reinterpret_cast<DWORD64>(module), 16).write();
}

void frames(CONTEXT context)
{
#ifdef _M_X64
    for (int i = 0; i < depth && context.Rip; ++i)
    {
        frame(context.Rip);
        DWORD64 base;
        if (auto *function = RtlLookupFunctionEntry(context.Rip, &base, nullptr))
        {
            void *data;
            DWORD64 establisher;
            RtlVirtualUnwind(UNW_FLAG_NHANDLER, base, context.Rip, function, &context, &data, &establisher, nullptr);
        }
        else
        {
            // A function without an entry has not moved the stack.
            context.Rip = *reinterpret_cast<DWORD64 *>(context.Rsp);
            context.Rsp += 8;
        }
    }
#else
    Q_UNUSED(context)
#endif
    CloseHandle(file);
}

void here(Line &error)
{
    if (!start(error))
        return;
    CONTEXT context;
    RtlCaptureContext(&context);
    frames(context);
}

LPTOP_LEVEL_EXCEPTION_FILTER next = nullptr;

LONG WINAPI failed(EXCEPTION_POINTERS *what)
{
    Line error;
    error.add("Error: 0x").number(what->ExceptionRecord->ExceptionCode, 16, 8);
    if (start(error))
        frames(*what->ContextRecord);
    return next ? next(what) : EXCEPTION_CONTINUE_SEARCH;
}

void aborted(int)
{
    Line error;
    here(error.add("Error: ABORT"));
}

QtMessageHandler messages = nullptr;

// Qt ends the program in a way that no handler sees.
void message(QtMsgType type, const QMessageLogContext &context, const QString &text)
{
    if (type == QtFatalMsg)
    {
        Line error;
        here(error.add("Error: QT"));
    }
    messages(type, context, text);
}
#else
Q_NEVER_INLINE void frames(int skip)
{
    void *found[depth];
    const int count = backtrace(found, depth);
    Dl_info own{}, info;
    dladdr(reinterpret_cast<void *>(&Crash::watch), &own);
    for (int i = skip; i < count; ++i)
    {
        if (!dladdr(found[i], &info) || !info.dli_fname)
            continue;
        Line line;
        if (info.dli_fbase == own.dli_fbase)
            line.add("zehin");
        else
        {
            const char *slash = std::strrchr(info.dli_fname, '/');
            line.add(slash ? slash + 1 : info.dli_fname, std::strlen(slash ? slash + 1 : info.dli_fname));
        }
        line.add("+").number(uint64_t(static_cast<char *>(found[i]) - static_cast<char *>(info.dli_fbase)), 16).write();
    }
    close(file);
}

struct Signal
{
    int number;
    const char *name;
};

constexpr Signal caught[] = {
    {SIGSEGV, "SIGSEGV"}, {SIGBUS, "SIGBUS"}, {SIGILL, "SIGILL"}, {SIGFPE, "SIGFPE"}, {SIGABRT, "SIGABRT"}};

void failed(int number, siginfo_t *what, void *)
{
    // Another program that ends this one with a signal is not an error here.
    if (what->si_code > 0 || what->si_pid == getpid())
    {
        // If the record hangs, the program still has to end.
        alarm(5);
        Line error;
        error.add("Error: ");
        for (const auto &[known, name] : caught)
            if (known == number)
                error.add(name);
        // The first two places are this handler and the way the system calls it.
        if (start(error))
            frames(3);
    }
    // The system goes on as if nobody had listened.
    raise(number);
}
#endif

// The core has given up. Its message stays here: it can quote the note.
void panicked(ZText source, uint32_t number)
{
    // A path of the computer that built the app. The last folders are enough.
    size_t from = source.len;
    for (int folders = 0; from > 0; --from)
        if ((source.ptr[from - 1] == '/' || source.ptr[from - 1] == '\\') && ++folders == 4)
            break;
    Line error;
    error.add("Error: PANIC at ").add(reinterpret_cast<const char *>(source.ptr) + from, source.len - from);
    for (size_t i = 0; i < error.size; ++i)
        if (error.text[i] == '\\')
            error.text[i] = '/';
    error.add(":").number(number, 10);
#ifdef Q_OS_WIN
    here(error);
#else
    if (start(error))
        frames(2);
#endif
}
} // namespace

void Crash::watch()
{
    const auto native = QDir::toNativeSeparators(path());
#ifdef Q_OS_WIN
    if (size_t(native.size()) >= std::size(place))
        return;
    place[native.toWCharArray(place)] = 0;
    // Room to write the record when the stack is full.
    ULONG reserve = 64 * 1024;
    SetThreadStackGuarantee(&reserve);
    next = SetUnhandledExceptionFilter(failed);
    std::signal(SIGABRT, aborted);
    _set_purecall_handler(std::abort);
    _set_invalid_parameter_handler(
        [](const wchar_t *, const wchar_t *, const wchar_t *, unsigned, uintptr_t) { std::abort(); });
    messages = qInstallMessageHandler(message);
#else
    const auto bytes = QFile::encodeName(native);
    if (size_t(bytes.size()) >= sizeof place)
        return;
    std::memcpy(place, bytes.constData(), size_t(bytes.size()) + 1);
    // The first call loads a library, which a broken program could not do.
    void *first[1];
    backtrace(first, 1);
    static char reserve[64 * 1024];
    stack_t stack{};
    stack.ss_sp = reserve;
    stack.ss_size = sizeof reserve;
    sigaltstack(&stack, nullptr);
    struct sigaction action{};
    action.sa_sigaction = failed;
    action.sa_flags = SA_SIGINFO | SA_ONSTACK | SA_RESETHAND | SA_NODEFER;
    sigemptyset(&action.sa_mask);
    for (const auto &[number, name] : caught)
        sigaction(number, &action, nullptr);
#endif
    z_on_panic(panicked);
}
#else
void Crash::watch() {}
#endif
