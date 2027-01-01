// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "keyboard.h"
#include <QGuiApplication>
#include <QInputMethod>
#include <QKeySequence>
#include <QTimer>

#if defined(Q_OS_WIN)
#include <windows.h>
#include <hidsdi.h>
#elif defined(Q_OS_LINUX)
#include "xkbkeys.h"
#include <QDir>
#include <QtGui/qguiapplication_platform.h>
#include <sys/mman.h>
#include <unistd.h>
#include <wayland-client.h>
#include <xkbcommon/xkbcommon-x11.h>
#endif

namespace
{
// The American layout, for when the system does not say which one it uses.
// Linux and Windows give these keys the same numbers.
constexpr struct
{
    int first;
    const char *plain;
    const char *shifted;
} rows[] = {
    {2, "1234567890-=", "!@#$%^&*()_+"},
    {16, "qwertyuiop[]", "QWERTYUIOP{}"},
    {30, "asdfghjkl;'`", "ASDFGHJKL:\"~"},
    {43, "\\zxcvbnm,./", "|ZXCVBNM<>?"},
};

// The number Qt gives a key that writes this.
int keyOf(const QString &text)
{
    return text.size() == 1 && text[0] > u' ' ? text[0].toUpper().unicode() : 0;
}
} // namespace

#if defined(Q_OS_LINUX)
Keyboard::Keys xkbKeys(xkb_keymap *map, xkb_layout_index_t layout)
{
    // A dead key writes nothing until the next one.
    static const QHash<xkb_keysym_t, QString> dead = {
        {XKB_KEY_dead_grave, "`"}, {XKB_KEY_dead_acute, "´"}, {XKB_KEY_dead_circumflex, "^"},
        {XKB_KEY_dead_tilde, "~"}, {XKB_KEY_dead_diaeresis, "¨"}, {XKB_KEY_dead_cedilla, "¸"},
        {XKB_KEY_dead_caron, "ˇ"}, {XKB_KEY_dead_abovering, "°"}, {XKB_KEY_dead_ogonek, "˛"},
        {XKB_KEY_dead_breve, "˘"}, {XKB_KEY_dead_doubleacute, "˝"}, {XKB_KEY_dead_abovedot, "˙"},
    };
    auto keys = Keyboard::american();
    for (auto it = keys.begin(); it != keys.end(); ++it)
    {
        const auto code = xkb_keycode_t(it.key() + 8);
        const auto count = xkb_keymap_num_layouts_for_key(map, code);
        if (!count)
            continue;
        const auto text = [&](xkb_level_index_t level) {
            const xkb_keysym_t *symbols;
            if (xkb_keymap_key_get_syms_by_level(map, code, qMin(layout, count - 1), level, &symbols) != 1)
                return QString();
            const auto character = char32_t(xkb_keysym_to_utf32(symbols[0]));
            return character > ' ' ? QString::fromUcs4(&character, 1) : dead.value(symbols[0]);
        };
        it->plain = text(0);
        it->shifted = text(1);
    }
    return keys;
}

struct Keyboard::System
{
    explicit System(Keyboard *keyboard) : owner(keyboard) {}
    ~System()
    {
        if (device)
            wl_keyboard_destroy(device);
        if (seat)
            wl_seat_destroy(seat);
        if (registry)
            wl_registry_destroy(registry);
        xkb_keymap_unref(map);
        xkb_context_unref(context);
    }

    // The window system tells every client its layout. Qt keeps it to itself.
    void listen(wl_display *display)
    {
        static const wl_registry_listener globals = {
            [](void *data, wl_registry *registry, uint32_t name, const char *interface, uint32_t) {
                auto *self = static_cast<System *>(data);
                if (self->seat || qstrcmp(interface, wl_seat_interface.name) != 0)
                    return;
                self->seat = static_cast<wl_seat *>(wl_registry_bind(registry, name, &wl_seat_interface, 1));
                static const wl_seat_listener seats = {
                    [](void *data, wl_seat *seat, uint32_t has) {
                        auto *self = static_cast<System *>(data);
                        if (!self->device && (has & WL_SEAT_CAPABILITY_KEYBOARD))
                        {
                            self->device = wl_seat_get_keyboard(seat);
                            wl_keyboard_add_listener(self->device, &events, self);
                        }
                    },
                    nullptr};
                wl_seat_add_listener(self->seat, &seats, self);
            },
            [](void *, wl_registry *, uint32_t) {}};
        registry = wl_display_get_registry(display);
        wl_registry_add_listener(registry, &globals, this);
        wl_display_flush(display);
    }

    void read(xcb_connection_t *connection)
    {
        const auto id = xkb_x11_get_core_keyboard_device_id(connection);
        auto *next = xkb_x11_keymap_new_from_device(context, connection, id, XKB_KEYMAP_COMPILE_NO_FLAGS);
        auto *state = next ? xkb_x11_state_new_from_device(next, connection, id) : nullptr;
        if (state)
        {
            layout = xkb_state_serialize_layout(state, XKB_STATE_LAYOUT_EFFECTIVE);
            xkb_state_unref(state);
            use(next);
        }
        else
            xkb_keymap_unref(next);
    }

    void use(xkb_keymap *next)
    {
        xkb_keymap_unref(map);
        map = next;
    }

    Keyboard *owner;
    bool asked = false;
    xkb_context *context = xkb_context_new(XKB_CONTEXT_NO_FLAGS);
    xkb_keymap *map = nullptr;
    xkb_layout_index_t layout = 0;
    wl_registry *registry = nullptr;
    wl_seat *seat = nullptr;
    wl_keyboard *device = nullptr;
    static const wl_keyboard_listener events;
};

const wl_keyboard_listener Keyboard::System::events = {
    [](void *data, wl_keyboard *, uint32_t format, int32_t file, uint32_t size) {
        auto *self = static_cast<System *>(data);
        auto *text = format == WL_KEYBOARD_KEYMAP_FORMAT_XKB_V1
            ? mmap(nullptr, size, PROT_READ, MAP_PRIVATE, file, 0) : MAP_FAILED;
        close(file);
        if (text == MAP_FAILED)
            return;
        auto *next = xkb_keymap_new_from_buffer(self->context, static_cast<char *>(text),
            qstrnlen(static_cast<char *>(text), size), XKB_KEYMAP_FORMAT_TEXT_V1, XKB_KEYMAP_COMPILE_NO_FLAGS);
        munmap(text, size);
        if (!next)
            return;
        self->use(next);
        self->owner->readLayout();
    },
    [](void *, wl_keyboard *, uint32_t, wl_surface *, wl_array *) {},
    [](void *, wl_keyboard *, uint32_t, wl_surface *) {},
    [](void *, wl_keyboard *, uint32_t, uint32_t, uint32_t, uint32_t) {},
    [](void *data, wl_keyboard *, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t group) {
        auto *self = static_cast<System *>(data);
        if (self->layout == group)
            return;
        self->layout = group;
        self->owner->readLayout();
    },
    nullptr};

static bool appleConnected()
{
    const QDir inputs("/sys/class/input");
    const auto read = [&](const QString &path) {
        QFile file(inputs.filePath(path));
        return file.open(QIODevice::ReadOnly) ? file.readAll().trimmed() : QByteArray();
    };
    const auto events = inputs.entryList({"event*"});
    return std::any_of(events.begin(), events.end(), [&](const QString &event) {
        // A trackpad has no key for the letter A, which is number 30.
        const auto has = read(event + "/device/capabilities/key").split(' ').last().toULongLong(nullptr, 16);
        return (has >> 30 & 1) && Keyboard::isApple(read(event + "/device/id/vendor").toUInt(nullptr, 16),
                                                    read(event + "/device/name"));
    });
}

void Keyboard::readLayout()
{
    if (!system->asked)
    {
        system->asked = true;
        if (auto *wayland = qGuiApp->nativeInterface<QNativeInterface::QWaylandApplication>())
            system->listen(wayland->display());
    }
    // The platform the tests run on has this interface too, but no connection.
    auto *x11 = qGuiApp->nativeInterface<QNativeInterface::QX11Application>();
    if (x11 && x11->connection() && QGuiApplication::platformName() == "xcb")
        system->read(x11->connection());
    setKeys(system->map ? xkbKeys(system->map, system->layout) : american(), mac);
}
#elif defined(Q_OS_WIN)
struct Keyboard::System
{
    explicit System(Keyboard *) {}
};

static bool appleConnected()
{
    UINT count = 0;
    GetRawInputDeviceList(nullptr, &count, sizeof(RAWINPUTDEVICELIST));
    QList<RAWINPUTDEVICELIST> devices(count);
    count = GetRawInputDeviceList(devices.data(), &count, sizeof(RAWINPUTDEVICELIST));
    if (count == UINT(-1))
        return false;
    devices.resize(count);
    return std::any_of(devices.begin(), devices.end(), [](const RAWINPUTDEVICELIST &device) {
        wchar_t path[512] = {};
        UINT size = 512;
        if (device.dwType != RIM_TYPEKEYBOARD ||
            int(GetRawInputDeviceInfoW(device.hDevice, RIDI_DEVICENAME, path, &size)) <= 0)
            return false;
        const auto file = CreateFileW(path, 0, FILE_SHARE_READ | FILE_SHARE_WRITE, nullptr, OPEN_EXISTING, 0, nullptr);
        if (file == INVALID_HANDLE_VALUE)
            return false;
        HIDD_ATTRIBUTES about{sizeof about, 0, 0, 0};
        wchar_t maker[127] = {};
        const bool known = HidD_GetAttributes(file, &about);
        HidD_GetManufacturerString(file, maker, sizeof maker);
        CloseHandle(file);
        return known && Keyboard::isApple(about.VendorID, QString::fromWCharArray(maker));
    });
}

void Keyboard::readLayout()
{
    const auto layout = GetKeyboardLayout(0);
    auto next = american();
    for (auto it = next.begin(); it != next.end(); ++it)
    {
        const auto key = MapVirtualKeyExW(it.key(), MAPVK_VSC_TO_VK_EX, layout);
        const auto text = [&](bool shift) {
            BYTE state[256] = {};
            state[VK_SHIFT] = shift ? 0x80 : 0;
            wchar_t out[8] = {};
            // 4 leaves the state of the keyboard alone. A dead key gives -1.
            const auto length = ToUnicodeEx(key, it.key(), state, out, 8, 4, layout);
            return length && out[0] > ' ' ? QString::fromWCharArray(out, qMax(1, length)) : QString();
        };
        it->plain = text(false);
        it->shifted = text(true);
        // Windows knows a key by the letter it has here, whatever it writes.
        if (key >= 'A' && key <= 'Z')
            it->latin = QChar(key);
    }
    setKeys(next, mac);
}
#else
struct Keyboard::System
{
    explicit System(Keyboard *) {}
};

static bool appleConnected()
{
#ifdef Q_OS_MACOS
    return true;
#else
    return false;
#endif
}

void Keyboard::readLayout() {}
#endif

void Keyboard::refresh()
{
    readLayout();
    setKeys(Keys(keys), appleConnected());
}

Keyboard::Keyboard(QObject *parent) : QObject(parent), system(std::make_unique<System>(this))
{
    connect(qGuiApp->inputMethod(), &QInputMethod::localeChanged, this, &Keyboard::readLayout);
    connect(qGuiApp, &QGuiApplication::applicationStateChanged, this, &Keyboard::readLayout);
    // The window comes first.
    QTimer::singleShot(300, this, &Keyboard::readLayout);
}

Keyboard::~Keyboard() = default;

Keyboard::Keys Keyboard::american()
{
    Keys keys;
    for (const auto &row : rows)
        for (int i = 0; row.plain[i]; i++)
            keys[row.first + i] = {QString(QLatin1Char(row.plain[i])), QString(QLatin1Char(row.shifted[i])),
                                   QLatin1Char(row.plain[i])};
    return keys;
}

// Other makers use the number of Apple too, for keyboards that say Ctrl and Alt.
bool Keyboard::isApple(uint vendor, const QString &name)
{
    return vendor == 0x004c || (vendor == 0x05ac && (name.contains("Apple") || name.startsWith("Magic ")));
}

void Keyboard::setKeys(const Keys &next, bool isApple)
{
    const auto before = letters();
    const bool same = mac == isApple;
    keys = next;
    mac = isApple;
    if (!same || before != letters())
        emit changed();
}

// The letter on the key, or the Latin one of its place when it writes another
// letter and no other key has that one. Ü is W on an Azerbaijani keyboard.
int Keyboard::shortcutKey(int code) const
{
    const auto key = keys.value(code);
    const int own = keyOf(key.plain);
    const int place = key.latin.toUpper().unicode();
    if ((own && own < 0x80) || !place || (own && own <= 0xff && !QChar(place).isLetter()))
        return own;
    for (const auto &other : keys)
        if (keyOf(other.plain) == place)
            return own;
    return place;
}

int Keyboard::named(int key) const
{
    for (auto it = keys.begin(); it != keys.end(); ++it)
        if (keyOf(it->plain) == key)
            return shortcutKey(it.key());
    return key;
}

QStringList Keyboard::sequences(const QString &shortcut) const
{
    const auto sequence = QKeySequence::fromString(shortcut, QKeySequence::PortableText);
    if (sequence.isEmpty())
        return {};
    QStringList result{shortcut};
    for (auto it = keys.begin(); it != keys.end(); ++it)
        if (const int own = keyOf(it->plain); own && own != sequence[0].key() && shortcutKey(it.key()) == sequence[0].key())
            result += QKeySequence(QKeyCombination(sequence[0].keyboardModifiers(), Qt::Key(own)))
                          .toString(QKeySequence::PortableText);
    return result;
}

QVariantMap Keyboard::letters() const
{
    const bool dotless = std::any_of(keys.begin(), keys.end(), [](const Key &key) { return key.plain == u"ı"; });
    QVariantMap result;
    for (auto it = keys.begin(); it != keys.end(); ++it)
    {
        auto text = it->plain == "i" && dotless ? QString(u'İ') : it->plain;
        if (text.size() == 1)
            text = text[0].toUpper();
        const int name = shortcutKey(it.key());
        const bool other = name && name != keyOf(it->plain) && !it->plain.isEmpty() && it->plain[0].isLetter();
        result[QString::number(it.key())] = QVariantMap{
            {"text", text}, {"latin", other ? QString(QChar(name)) : QString()}};
    }
    return result;
}

QStringList Keyboard::pressed(const QString &shortcut) const
{
    const auto sequence = QKeySequence::fromString(shortcut, QKeySequence::PortableText);
    if (sequence.isEmpty())
        return {};
    const auto key = sequence[0].key();
    const auto modifiers = sequence[0].keyboardModifiers();
    QStringList result;
#ifdef Q_OS_MACOS
    const QString control = "meta", meta = "ctrl";
#else
    const QString control = "ctrl", meta = "meta";
#endif
    if (modifiers & Qt::ControlModifier)
        result += control;
    if (modifiers & Qt::AltModifier)
        result += "alt";
    if (modifiers & Qt::MetaModifier)
        result += meta;
    if (modifiers & Qt::ShiftModifier)
        result += "shift";

    for (auto it = keys.begin(); it != keys.end(); ++it)
        if (shortcutKey(it.key()) == key || keyOf(it->plain) == key)
            return result + QStringList{QString::number(it.key())};
    for (auto it = keys.begin(); it != keys.end(); ++it)
        if (keyOf(it->shifted) == key)
        {
            if (!result.contains("shift"))
                result += "shift";
            return result + QStringList{QString::number(it.key())};
        }
    static const QMap<int, QString> names = {
        {Qt::Key_Return, "enter"}, {Qt::Key_Enter, "enter"}, {Qt::Key_Tab, "tab"}, {Qt::Key_Backtab, "tab"},
        {Qt::Key_Backspace, "backspace"}, {Qt::Key_Escape, "esc"}, {Qt::Key_Delete, "delete"},
        {Qt::Key_Space, "space"}, {Qt::Key_Left, "left"}, {Qt::Key_Right, "right"}, {Qt::Key_Up, "up"},
        {Qt::Key_Down, "down"},
    };
    if (key >= Qt::Key_F1 && key <= Qt::Key_F12)
        result += "f" + QString::number(key - Qt::Key_F1 + 1);
    else if (names.contains(key))
        result += names[key];
    return result;
}
