// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "callout.h"
#include "editor.h"
#include <QPainter>
#include <QSvgRenderer>

const char *const chevronDown = R"(<path d="M5 7.25 9 11.25l4-4"/>)";
const char *const chevronRight = R"(<path d="M7 5l4 4-4 4"/>)";

Callout callout(uint8_t kind, const EditorStyle &s)
{
    static constexpr auto pen = R"(<path d="m3 15 .75-3.5L12 3.25 14.75 6 6.5 14.25zM10.25 5 13 7.75"/>)";
    switch (kind) {
    case ZAbstract:
        return { Editor::tr("Summary"), s.blue, R"(<path d="M3 4.5h12M3 9h12M3 13.5h7"/>)" };
    case ZInfo:
        return { Editor::tr("Info"), s.blue,
            R"(<path d="M2.75 2.75h12.5v12.5H2.75zM9 8.25v4.25"/><path class="d" d="M8.1 5.2h1.8V7H8.1z"/>)" };
    case ZTodo:
        return { Editor::tr("To do"), s.blue,
            R"(<path d="M2.75 2.75h12.5v12.5H2.75z"/><path d="m5.75 9.25 2.5 2.5 4.25-5"/>)" };
    case ZTip:
        return { Editor::tr("Tip"), s.green,
            R"(<path d="M9 2.5 11 7l4.5 2L11 11 9 15.5 7 11 2.5 9 7 7z"/>)" };
    case ZImportant:
        return { Editor::tr("Important"), s.violet,
            R"(<path d="M2.75 2.75h12.5v9.5H9l-3.25 3v-3h-3zM9 4.75v3.5"/><path class="d" d="M8.1 9h1.8v1.6H8.1z"/>)" };
    case ZSuccess:
        return { Editor::tr("Done"), s.green, R"(<path d="m3.5 9.25 3.75 3.75L14.5 5"/>)" };
    case ZQuestion:
        return { Editor::tr("Question"), s.amber,
            R"(<path d="M5.75 6.25a3.25 3.25 0 1 1 4.9 2.8C9.5 9.7 9 10.3 9 11.75"/><path class="d" d="M8.1 13.25h1.8V15H8.1z"/>)" };
    case ZWarning:
        return { Editor::tr("Warning"), s.amber,
            R"(<path d="M9 3 15.75 15H2.25zM9 7v3.75"/><path class="d" d="M8.1 11.75h1.8v1.6H8.1z"/>)" };
    case ZFailure:
        return { Editor::tr("Failure"), s.red, R"(<path d="m4.5 4.5 9 9M13.5 4.5l-9 9"/>)" };
    case ZDanger:
        return { Editor::tr("Danger"), s.red, R"(<path d="M10.5 2.5 4 10.25h4.5l-1 5.25L14 7.75H9.5z"/>)" };
    case ZBug:
        return { Editor::tr("Bug"), s.red,
            R"(<path d="M5.75 7h6.5v4.5a3.25 3.25 0 0 1-6.5 0zM6.75 7a2.25 2.25 0 0 1 4.5 0M2.5 5.5l3.25 2.25M15.5 5.5l-3.25 2.25M2 10.5h3.75M16 10.5h-3.75M3 15.25l3.25-2M15 15.25l-3.25-2"/>)" };
    case ZExample:
        return { Editor::tr("Example"), s.violet,
            R"(<path class="d" d="M2.5 3.75H5v2.5H2.5zM2.5 7.75H5v2.5H2.5zM2.5 11.75H5v2.5H2.5z"/><path d="M7.5 5h8M7.5 9h8M7.5 13h8"/>)" };
    case ZQuoteBox:
        return { Editor::tr("Quote"), s.ink3,
            R"(<path class="d" d="M2.75 4h3v10h-3z"/><path d="M8.5 5.25h7M8.5 9h7M8.5 12.75H13"/>)" };
    default:
        return { Editor::tr("Note"), s.blue, pen };
    }
}

QImage drawIcon(const char *outlines, QColor color, int size)
{
    const auto name = color.name().toLatin1();
    const auto body = QByteArray(outlines).replace(
        "class=\"d\"", "fill=\"" + name + "\" stroke=\"none\"");
    QSvgRenderer svg(QByteArray("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 18 18\" "
                                "fill=\"none\" stroke-width=\"1.5\" stroke=\"")
        + name + "\">" + body + "</svg>");
    QImage image(size, size, QImage::Format_ARGB32_Premultiplied);
    image.fill(Qt::transparent);
    QPainter painter(&image);
    svg.render(&painter);
    return image;
}
