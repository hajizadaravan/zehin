// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "workspace.h"

#include <QJsonDocument>
#include <QRegularExpression>

namespace
{
QString ordinal(int value, const QLocale &locale)
{
    const auto n = QString::number(value);
    const int last = value % 10;
    if (locale.language() == QLocale::Azerbaijani)
    {
        if (!last)
        {
            static const QStringList tens{"cü", "cu", "ci", "cu", "cı", "ci", "cı", "ci", "ci", "cı"};
            return n + '-' + tens.at(value / 10 % 10);
        }
        static const QStringList units{"cı", "ci", "ci", "cü", "cü", "ci", "cı", "ci", "ci", "cu"};
        return n + '-' + units.at(last);
    }
    if (value % 100 >= 11 && value % 100 <= 13)
        return n + "th";
    return n + (last == 1 ? "st" : last == 2 ? "nd" : last == 3 ? "rd" : "th");
}

// Moment uses upper-case letters for days of the month and lower-case
// letters for weekdays. Text between brackets is always literal.
QString formatted(QDate date, const QString &pattern, const QLocale &locale)
{
    static const QRegularExpression tokens(
        R"(\[([^\]]*)\]|\\(.)|YYYY|YY|Y|MMMM|MMM|MM|Mo?|DDDD|DDDo?|DD|Do?|dddd|ddd|dd|do?|GGGG|GG|gggg|gg|WW|Wo?|ww|wo?|E|e|Qo?|LL|L|ll|l|.)",
        QRegularExpression::DotMatchesEverythingOption);
    const int day = date.day(), month = date.month(), weekday = date.dayOfWeek();
    int isoYear;
    const int isoWeek = date.weekNumber(&isoYear);
    const int localDay = (weekday + 7 - locale.firstDayOfWeek()) % 7;
    // With Sunday first, the week containing January 1 starts the year.
    const auto end = date.addDays(6 - localDay);
    const bool sunday = locale.firstDayOfWeek() == Qt::Sunday;
    const int localYear = sunday ? end.year() : isoYear;
    const int localWeek = sunday ? (end.dayOfYear() + 6) / 7 : isoWeek;

    QString result;
    auto it = tokens.globalMatch(pattern);
    while (it.hasNext())
    {
        const auto part = it.next();
        const auto token = part.capturedView();
        const auto number = [&](int value, int digits = 1) {
            return token.endsWith('o') ? ordinal(value, locale)
                                       : QString::number(value).rightJustified(digits, '0');
        };
        const int width = int(token.size());
        if (part.hasCaptured(1))
            result += part.capturedView(1);
        else if (part.hasCaptured(2))
            result += part.capturedView(2);
        else if (token == u"MMMM" || token == u"MMM")
            result += locale.monthName(month, width == 4 ? QLocale::LongFormat : QLocale::ShortFormat);
        else if (token.startsWith(u"dd"))
        {
            const auto name = locale.dayName(weekday, width == 4 ? QLocale::LongFormat : QLocale::ShortFormat);
            result += width == 2 ? name.left(2) : name;
        }
        else if (token.startsWith('Y') || token.startsWith('G') || token.startsWith('g'))
        {
            const int y = token.front() == 'Y' ? date.year() : token.front() == 'G' ? isoYear : localYear;
            result += number(width == 2 ? y % 100 : y, width);
        }
        else if (token.startsWith('M'))
            result += number(month, width);
        else if (token.startsWith('D'))
            result += width > 2 ? number(date.dayOfYear(), token == u"DDDD" ? 3 : 1) : number(day, width);
        else if (token.startsWith('d') || token == u"E" || token == u"e")
            result += number(token == u"E" ? weekday : token == u"e" ? localDay : weekday % 7);
        else if (token.startsWith('W') || token.startsWith('w'))
            result += number(token.front() == 'W' ? isoWeek : localWeek, width);
        else if (token.startsWith('Q'))
            result += number((month + 2) / 3);
        else if (token.startsWith('L') || token.startsWith('l'))
        {
            const bool az = locale.language() == QLocale::Azerbaijani;
            const bool full = token.front() == 'L';
            if (width == 1)
                result += date.toString(az ? (full ? "dd.MM.yyyy" : "d.M.yyyy") : (full ? "MM/dd/yyyy" : "M/d/yyyy"));
            else
                result += locale.toString(date, az ? (full ? "d MMMM yyyy" : "d MMM yyyy")
                                                   : (full ? "MMMM d, yyyy" : "MMM d, yyyy"));
        }
        else
            result += token;
    }
    return result;
}
} // namespace

// The folder may be a link, but not the file in it: somebody else could have
// put that there.
static QJsonObject settingsIn(const QString &root, const QString &name)
{
    QFile file(QDir(root).filePath(name));
    const QFileInfo info(file);
    if (root.isEmpty() || !info.isFile() || info.canonicalFilePath() != info.absoluteFilePath() ||
        !file.open(QIODevice::ReadOnly))
        return {};
    return QJsonDocument::fromJson(file.read(65536)).object();
}

void Workspace::readDaily()
{
    obsidian = settingsIn(root, ".obsidian/daily-notes.json");
    // Agents write the days into the folder named here. Both should use one.
    if (!obsidian.contains("folder"))
        if (const QJsonValue days = settingsIn(root, ".zehin/memory.json").value("daily");
            days.isString())
            obsidian["folder"] = days;
    emit dailyChanged();
}

QString Workspace::dailyFolder() const
{
    auto folder = daily["folder"].toString(obsidian["folder"].toString("Daily"));
    while (folder.endsWith('/'))
        folder.chop(1);
    return folder;
}

QString Workspace::dailyFormat() const
{
    const auto format = daily["format"].toString(obsidian["format"].toString());
    return format.isEmpty() ? "YYYY-MM-DD" : format;
}

QVariantMap Workspace::dailyPreview(QString folder, QString format) const
{
    const auto name = formatted(today(), format, preferences.locale());
    const auto path = folder.isEmpty() ? name : folder + '/' + name;
    const auto error = nameError(path);
    return {{"error", error}, {"path", error.isEmpty() ? path + ".md" : QString()}};
}

bool Workspace::setDaily(QString folder, QString format)
{
    if (!vault)
        return false;
    if (const auto error = dailyPreview(folder, format)["error"].toString(); !error.isEmpty())
        return fail(error);
    if (folder != dailyFolder())
        daily["folder"] = folder;
    if (format != dailyFormat())
        daily["format"] = format;
    checkpoint.start();
    emit dailyChanged();
    return true;
}

void Workspace::resetDaily()
{
    daily = {};
    readDaily();
    checkpoint.start();
}

bool Workspace::openDaily()
{
    if (!vault)
        return false;
    readDaily();
    const auto preview = dailyPreview(dailyFolder(), dailyFormat());
    if (const auto error = preview["error"].toString(); !error.isEmpty())
        return fail(error);
    return openNamed(preview["path"].toString().chopped(3), preferences.opensNewTab());
}
