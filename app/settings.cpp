// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "settings.h"
#include "formula.h"
#include "workspace.h"
#include <QDesktopServices>
#include <QFontDatabase>
#include <QJsonDocument>
#include <QKeySequence>
#include <QMetaProperty>
#include <QSaveFile>
#include <QStandardPaths>
#include <QTranslator>

namespace
{
struct Command
{
    const char *id;
    const char *label;
    const char *key;
};

constexpr Command commandsList[] = {
    {"filter", QT_TRANSLATE_NOOP("Settings", "Search in all notes"), "Ctrl+K"},
    {"quickOpen", QT_TRANSLATE_NOOP("Settings", "Go to a note"), "Ctrl+P"},
    {"daily", QT_TRANSLATE_NOOP("Settings", "Today’s note"), "Ctrl+D"},
    {"links", QT_TRANSLATE_NOOP("Settings", "Links to this note"), "Ctrl+Shift+K"},
    {"openFolder", QT_TRANSLATE_NOOP("Settings", "Open a folder"), "Ctrl+O"},
    {"back", QT_TRANSLATE_NOOP("Settings", "Back"), "Alt+Left"},
    {"forward", QT_TRANSLATE_NOOP("Settings", "Forward"), "Alt+Right"},
    {"closeTab", QT_TRANSLATE_NOOP("Settings", "Close tab"), "Ctrl+W"},
    {"reopen", QT_TRANSLATE_NOOP("Settings", "Reopen closed tab"), "Ctrl+Shift+T"},
    {"nextTab", QT_TRANSLATE_NOOP("Settings", "Next tab"), "Ctrl+Tab"},
    {"settings", QT_TRANSLATE_NOOP("Settings", "Settings"), "Ctrl+,"},
    {"sidebar", QT_TRANSLATE_NOOP("Settings", "Show or hide sidebar"), "Ctrl+."},
    {"theme", QT_TRANSLATE_NOOP("Settings", "Day or night"), "Ctrl+Shift+L"},
    {"reading", QT_TRANSLATE_NOOP("Settings", "Reading mode"), "Ctrl+E"},
    {"newNote", QT_TRANSLATE_NOOP("Settings", "New note"), "Ctrl+N"},
    {"bold", QT_TRANSLATE_NOOP("Settings", "Bold"), "Ctrl+B"},
    {"italic", QT_TRANSLATE_NOOP("Settings", "Italic"), "Ctrl+I"},
    {"task", QT_TRANSLATE_NOOP("Settings", "Toggle task"), "Ctrl+Return"},
    {"undo", QT_TRANSLATE_NOOP("Settings", "Undo"), "Ctrl+Z"},
    {"redo", QT_TRANSLATE_NOOP("Settings", "Redo"), "Ctrl+Shift+Z"},
};

// The editor and every text field keep these for themselves.
constexpr Command fixedList[] = {
    {"copy", QT_TRANSLATE_NOOP("Settings", "Copy"), "Ctrl+C"},
    {"cut", QT_TRANSLATE_NOOP("Settings", "Cut"), "Ctrl+X"},
    {"paste", QT_TRANSLATE_NOOP("Settings", "Paste"), "Ctrl+V"},
    {"selectAll", QT_TRANSLATE_NOOP("Settings", "Select all"), "Ctrl+A"},
};

bool movesCursor(int key, int modifiers)
{
    static const QList<int> keys = {Qt::Key_Left, Qt::Key_Right, Qt::Key_Up, Qt::Key_Down, Qt::Key_Home,
                                    Qt::Key_End, Qt::Key_Backspace, Qt::Key_Delete};
    return (modifiers & Qt::ControlModifier) && !(modifiers & Qt::AltModifier) && keys.contains(key);
}

QJsonObject readFile(const QString &path)
{
    QFile file(path);
    return file.open(QIODevice::ReadOnly) ? QJsonDocument::fromJson(file.readAll()).object()
                                          : QJsonObject();
}

// Puts what has changed since `before` into `target`, group by group.
void apply(QJsonObject &target, const QJsonObject &before, const QJsonObject &now)
{
    for (auto it = now.begin(); it != now.end(); ++it)
    {
        const auto old = before[it.key()];
        if (it->isObject())
        {
            auto group = target[it.key()].toObject();
            apply(group, old.toObject(), it->toObject());
            target[it.key()] = group;
        }
        else if (old != *it || !target.contains(it.key()))
            target[it.key()] = *it;
    }
}

bool valid(const QString &name, const QJsonValue &value, const QJsonValue &fallback)
{
    if (value.type() != fallback.type())
        return false;
    static const QHash<QString, QStringList> choices = {
        {"startup", {"tabs", "empty"}},
        {"language", {"system", "en", "az"}},
        {"theme", {"system", "day", "night"}},
        {"palette", {"ink", "bloom", "grey", "contrast", "system"}},
        {"titleButtons", {"system", "right", "left", "hidden"}},
        {"animation", {"full", "short", "none"}},
        {"mathFace", {"zehin", "classic"}},
        {"fontFamily", {"archivo", "system", "mono"}},
        {"headings", {"wide", "normal", "narrow"}},
        {"markers", {"cursor", "always"}},
    };
    if (value.isString())
        return choices.value(name).contains(value.toString());
    if (value.isBool())
        return true;
    const auto n = value.toDouble();
    if (name == "density")
        return n == 30 || n == 26 || n == 35;
    if (name == "tabSize")
        return n == 2 || n == 4;
    if (name == "sidebarWidth")
        return n >= 200 && n <= 300 && n == int(n);
    if (name == "bodySize")
        return n >= 13 && n <= 21 && n == int(n);
    if (name == "scrollSpeed")
        return n >= 0.5 && n <= 3;
    if (name == "lineHeight")
        return n >= 1.4 && n <= 1.95;
    if (name == "lineWidth")
        return n >= 500 && n <= 800 && n == int(n);
    if (name == "paragraphGap")
        return n >= 0 && n <= 16 && n == int(n);
    if (name == "codeSize")
        return n >= 11 && n <= 17;
    return false;
}

QString sequence(int key, int modifiers)
{
    if (key == Qt::Key_Enter)
        key = Qt::Key_Return;
    auto mods = Qt::KeyboardModifiers::fromInt(modifiers) & ~Qt::KeypadModifier;
    return QKeySequence(QKeyCombination(mods, Qt::Key(key))).toString(QKeySequence::PortableText);
}
} // namespace

Settings *Settings::create(QQmlEngine *engine, QJSEngine *)
{
    auto *workspace = engine->singletonInstance<Workspace *>("Zehin.App", "Workspace");
    auto *settings = workspace->settings();
    QQmlEngine::setObjectOwnership(settings, QQmlEngine::CppOwnership);
    auto *translator = new QTranslator(engine);
    const auto translate = [engine, settings, translator, workspace] {
        const auto locale = settings->locale();
        const auto language = QLocale::languageToCode(locale.language());
        if (translator->property("language") == language)
            return;
        translator->setProperty("language", language);
        QCoreApplication::removeTranslator(translator);
        if (translator->load(":/i18n/zehin_" + language + ".qm"))
            QCoreApplication::installTranslator(translator);
        QLocale::setDefault(locale);
        engine->setUiLanguage(locale.bcp47Name());
        workspace->memory()->retranslate();
        // The first call comes while the window is still being built.
        QMetaObject::invokeMethod(engine, &QQmlEngine::retranslate, Qt::QueuedConnection);
    };
    connect(settings, &Settings::changed, engine, translate);
    translate();
    return settings;
}

static QString settingsPath()
{
    return QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation) +
           "/zehin/settings.json";
}

bool Settings::automaticUpdatesAllowed()
{
    // Another open window may have turned off updates.
    return readFile(settingsPath()).value("automaticUpdates").toBool(false);
}

Settings::Settings(QObject *parent) : QObject(parent)
{
    for (const auto &cmd : commandsList)
        keys[cmd.id] = cmd.key;
    defaults = written = values();
    path = settingsPath();
    QFile file(path);
    if (file.open(QIODevice::ReadOnly))
    {
        auto json = QJsonDocument::fromJson(file.readAll());
        file.close();
        if (!json.isObject())
        {
            QString backup = path + ".broken";
            for (int i = 2; QFile::exists(backup); ++i)
                backup = path + ".broken." + QString::number(i);
            if (!file.rename(backup))
                path.clear();
        }
        else
        {
            document = json.object();
            // Up to version 75 everybody had them on the right without a choice.
            const auto old = document.value("windowButtons");
            if (!document.contains("titleButtons") && (old == "left" || old == "hidden"))
                document["titleButtons"] = old;
            load(document);
            apply(written, {}, document);
        }
    }
    else if (file.exists())
        path.clear();
    // A slider changes its value many times before it is let go.
    pending.setSingleShot(true);
    pending.setInterval(250);
    connect(&pending, &QTimer::timeout, this, &Settings::save);
    connect(this, &Settings::changed, &pending, qOverload<>(&QTimer::start));
}

Settings::~Settings()
{
    if (pending.isActive())
        save();
}

QJsonObject Settings::values() const
{
    QJsonObject result;
    const auto &meta = staticMetaObject;
    for (int i = meta.propertyOffset(); i < meta.propertyCount(); i++)
    {
        auto field = meta.property(i);
        if (field.isWritable())
            result[field.name()] = QJsonValue::fromVariant(field.read(this));
    }
    result["shortcuts"] = QJsonObject::fromVariantMap(keys);
    return result;
}

void Settings::load(const QJsonObject &values)
{
    QSignalBlocker block(this);
    for (auto it = values.begin(); it != values.end(); ++it)
    {
        auto name = it.key();
        if (defaults.contains(name) && valid(name, it.value(), defaults[name]))
            setProperty(name.toUtf8(), it.value().toVariant());
    }
    auto saved = values["shortcuts"].toObject();
    QSet<QString> taken;
    auto next = defaults["shortcuts"].toObject().toVariantMap();
    for (auto &cmd : commandsList)
    {
        auto key = saved[cmd.id].toString(cmd.key);
        auto parsed = QKeySequence::fromString(key, QKeySequence::PortableText);
        if (parsed.count() != 1 || parsed.toString(QKeySequence::PortableText) != key ||
            taken.contains(key))
            return;
        taken.insert(key);
        next[cmd.id] = key;
    }
    keys = next;
}

void Settings::reset()
{
    load(defaults);
    emit changed();
}

void Settings::save()
{
    if (path.isEmpty())
    {
        emit failed(tr("Settings are not saved, because the settings file cannot be read."));
        return;
    }
    // Another window may have saved settings of its own in the meantime.
    if (const auto latest = readFile(path); !latest.isEmpty())
        document = latest;
    const auto current = values();
    apply(document, written, current);
    QSaveFile file(path);
    auto bytes = QJsonDocument(document).toJson();
    if (!QDir().mkpath(QFileInfo(path).absolutePath()) ||
        !file.open(QIODevice::WriteOnly) || file.write(bytes) != bytes.size() || !file.commit())
        emit failed(tr("Could not save settings. %1").arg(file.errorString()));
    else
        written = current;
}

QVariantList Settings::commands() const
{
    QVariantList items;
    for (auto &cmd : commandsList)
        items.append(QVariantMap{{"id", cmd.id}, {"name", tr(cmd.label)}, {"key", keys.value(cmd.id)}});
    return items;
}

QString Settings::assign(QString command, int key, int modifiers)
{
    const auto text = sequence(key, modifiers);
    if (!keys.contains(command) || text.isEmpty() ||
        (!(modifiers & (Qt::ControlModifier | Qt::AltModifier | Qt::MetaModifier)) &&
         (key < Qt::Key_F1 || key > Qt::Key_F35)))
        return tr("Use Ctrl, Alt or a function key.");
    for (auto &cmd : commandsList)
        if (keys.value(cmd.id) == text && cmd.id != command)
            return tr("%1 is already used by %2.").arg(text, tr(cmd.label));
    for (auto &cmd : fixedList)
        if (text == cmd.key)
            return tr("%1 is already used by %2.").arg(text, tr(cmd.label));
    if (movesCursor(key, modifiers))
        return tr("%1 moves the cursor in the text. Use another shortcut.").arg(text);
    keys[command] = text;
    emit changed();
    return {};
}

bool Settings::isEditorShortcut(int key, int modifiers) const
{
    const auto text = sequence(key, modifiers);
    return text == "Ctrl+B" || text == "Ctrl+I" || text == "Ctrl+Return" || text == "Ctrl+Z" ||
           text == "Ctrl+Shift+Z";
}

QString Settings::systemFont() const
{
    return QFontDatabase::systemFont(QFontDatabase::GeneralFont).family();
}

QString Settings::version() const
{
    return ZEHIN_VERSION;
}

QString Settings::nameOf(const QString &version)
{
    const auto name = version.section('.', 0, 1);
    return version.endsWith("-alpha") ? name + " Alpha" : version.endsWith("-beta") ? name + " Beta" : name;
}

void Settings::showSource()
{
    if (!QDesktopServices::openUrl(QUrl(QStringLiteral(ZEHIN_SOURCE))))
        emit failed(tr("The page with the source code could not be opened."));
}

bool Settings::mathFaces() const
{
    return FormulaCache::hasZehinFace();
}

QString Settings::licenses() const
{
    QFile file(":/licenses/crates.txt");
    if (!file.open(QIODevice::ReadOnly))
        return {};
    auto list = QString::fromUtf8(file.readAll());
    for (const auto *name : { ":/licenses/math.txt", ":/licenses/icons.txt" }) {
        QFile more(name);
        if (more.open(QIODevice::ReadOnly))
            list += "\n" + QString::fromUtf8(more.readAll());
    }
    return list;
}
