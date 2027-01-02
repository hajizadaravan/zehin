// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once
#include "linelayout.h"
#include "wheelmotion.h"
#include <QQuickItem>
#include <QElapsedTimer>
#include <QVariantAnimation>
#include <QCache>
#include <QSet>
#include <functional>
#include <optional>

class Editor : public QQuickItem
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(Note *note READ note WRITE setNote NOTIFY noteChanged)
    Q_PROPERTY(EditorStyle *style READ style WRITE setStyle NOTIFY styleChanged)
    Q_PROPERTY(double contentY READ contentY WRITE setContentY NOTIFY contentYChanged)
    Q_PROPERTY(double contentHeight READ contentHeight NOTIFY contentHeightChanged)
    Q_PROPERTY(double headerHeight READ headerHeight WRITE setHeaderHeight NOTIFY headerHeightChanged)
    Q_PROPERTY(bool showMarkers READ showMarkers WRITE setShowMarkers NOTIFY showMarkersChanged)
    // The note can be read, searched and copied, but not changed. No line shows its signs.
    Q_PROPERTY(bool reading READ isReading WRITE setReading NOTIFY readingChanged)
    Q_PROPERTY(bool inTable READ inTable NOTIFY cursorMoved)
    Q_PROPERTY(bool selected READ isSelected NOTIFY cursorMoved)
    Q_PROPERTY(bool canUndo READ canUndo NOTIFY cursorMoved)
    Q_PROPERTY(bool canRedo READ canRedo NOTIFY cursorMoved)
    Q_PROPERTY(QString blockKind READ blockKind NOTIFY cursorMoved)
    Q_PROPERTY(bool closeBrackets MEMBER closeBrackets NOTIFY settingsChanged)
    Q_PROPERTY(bool centerCursor MEMBER centerCursor NOTIFY settingsChanged)
    Q_PROPERTY(int tabSize MEMBER tabSize NOTIFY settingsChanged)
    Q_PROPERTY(bool lineNumbers MEMBER lineNumbers NOTIFY settingsChanged)
    // The names of callouts and properties follow it.
    Q_PROPERTY(QString language MEMBER language NOTIFY settingsChanged)
    Q_PROPERTY(QString vaultRoot MEMBER vaultRoot NOTIFY vaultRootChanged)
    Q_PROPERTY(double scrollSpeed MEMBER scrollSpeed NOTIFY wheelSettingsChanged)
    Q_PROPERTY(int wheelDuration MEMBER wheelDuration NOTIFY wheelSettingsChanged)
    // How long a change takes to settle, in milliseconds. At 0 nothing moves.
    Q_PROPERTY(int motion MEMBER motion NOTIFY settingsChanged)
    Q_PROPERTY(bool showAuthors READ showAuthors WRITE setShowAuthors NOTIFY showAuthorsChanged)
    Q_PROPERTY(QString hoveredAuthorText READ hoveredAuthorText NOTIFY hoveredAuthorChanged)
    Q_PROPERTY(QRectF hoveredAuthorRect READ hoveredAuthorRect NOTIFY hoveredAuthorChanged)
    Q_PROPERTY(int hoveredAuthorLine READ hoveredAuthorLine NOTIFY hoveredAuthorChanged)
    Q_PROPERTY(QString hoveredAuthorAgent READ hoveredAuthorAgent NOTIFY hoveredAuthorChanged)
    Q_PROPERTY(QString cursorAuthorAgent READ cursorAuthorAgent NOTIFY cursorAuthorChanged)
    Q_PROPERTY(QString cursorAuthorText READ cursorAuthorText NOTIFY cursorAuthorChanged)
    Q_PROPERTY(QRectF cursorAuthorRect READ cursorAuthorRect NOTIFY cursorAuthorChanged)
    Q_PROPERTY(QString activeConflictId READ activeConflictId WRITE setActiveConflictId NOTIFY activeConflictIdChanged)
    Q_PROPERTY(bool showConflictLeadOut READ showConflictLeadOut WRITE setShowConflictLeadOut NOTIFY showConflictLeadOutChanged)
    Q_PROPERTY(QVariantList conflictAnchors READ conflictAnchors NOTIFY conflictAnchorsChanged)
public:
    struct ConflictMark {
        QString id;
        int line = 0;
        int from = 0;
        int to = 0;
        QList<QPair<int, int>> parts;
        bool operator==(const ConflictMark &) const = default;
    };
    QString activeConflictId() const { return activeConflict; }
    void setActiveConflictId(const QString &id);
    bool showConflictLeadOut() const { return conflictLead; }
    void setShowConflictLeadOut(bool on);
    void setConflicts(const QList<ConflictMark> &marks);
    void clearConflicts();
    QVariantList conflictAnchors() const { return anchors; }
    struct LineAuthor {
        enum Kind : uint8_t { None, You, Through, Agent, Outside, Unknown };
        Kind kind = None;
        QString agent;
        QString model;
        QString session;
        qint64 time = 0;
        bool remote = false;
        bool unsaved = false;
        bool fromBefore = false;
        bool operator==(const LineAuthor &) const = default;
    };
    static QString agentDisplayName(const QString &id);
    static QString formatAuthor(const LineAuthor &author);
    bool showAuthors() const { return showAuthorMarks; }
    void setShowAuthors(bool);
    void setAuthors(const QList<LineAuthor> &authors);
    void clearAuthors();
    Q_INVOKABLE QVariantMap lineAuthor(int line) const;
    Q_INVOKABLE QRectF authorMarkRect(int line);
    QString hoveredAuthorText() const;
    QRectF hoveredAuthorRect() const { return hoveredMarkBox; }
    int hoveredAuthorLine() const { return hoveredMarkLine; }
    QString cursorAuthorText() const;
    QString hoveredAuthorAgent() const { return lineAuthors.value(hoveredMarkLine).agent; }
    QString cursorAuthorAgent() const { return lineAuthors.value(int(caret.line)).agent; }
    QRectF cursorAuthorRect() const { return cursorMarkBox; }
    Q_INVOKABLE void reloadImages();
    bool canUndo() const { return doc && doc->canUndo(); }
    bool canRedo() const { return doc && doc->canRedo(); }
    QString blockKind() const;
    bool isSelected() const { return anchor != caret; }
    QString selectedText() const { return doc ? doc->slice(anchor, caret) : QString(); }
    Q_INVOKABLE void format(QString what);
    Q_INVOKABLE void setBlock(QString kind);
    Q_INVOKABLE void undo();
    Q_INVOKABLE void redo();
    Q_INVOKABLE void toggleTask();
    Q_INVOKABLE void copy();
    Q_INVOKABLE void cut();
    Q_INVOKABLE void paste();
    Q_INVOKABLE void selectAll();
    Q_INVOKABLE void setCursor(int line, int column);
    // Brings the line to the top, with the cursor in it.
    Q_INVOKABLE void goTo(int line);
    // Selects a part of a line and brings it into view with some text above it.
    Q_INVOKABLE void showMatch(int line, int from, int to);
    // For a menu at this point: takes the cursor there, unless it is in the
    // selection, and says which word or cell the menu is about.
    Q_INVOKABLE QRectF grab(QPointF point);
    // rowAbove, rowBelow, columnLeft, columnRight, removeRow or removeColumn.
    Q_INVOKABLE void changeTable(const QString &what);
    bool inTable() const { return doc && isRow(int(caret.line)); }
    bool isReading() const { return reading; }
    void setReading(bool);
    // The link under this point. One that shows its signs is text, unless asked for.
    Note::Link linkAt(QPointF point, bool always = false);
    // Where the cursor goes in a note that has just been opened: below the
    // front matter.
    ZPos start() const;
    QVariant inputMethodQuery(Qt::InputMethodQuery query) const override;
    explicit Editor(QQuickItem *parent = nullptr);
    ~Editor() override;
    Note *note() const { return doc; }
    EditorStyle *style() const { return look; }
    double contentY() const { return scroll; }
    double contentHeight() const { return header + heights.total() + 70 + qMax(0., drop()); }
    double headerHeight() const { return header; }
    bool showMarkers() const { return sourceView; }
    void setNote(Note *);
    void setStyle(EditorStyle *);
    void setContentY(double);
    void setHeaderHeight(double);
    void setShowMarkers(bool);
    int layoutCount() const { return built; }
    int firstVisibleLine() const { return heights.at(scroll - header); }
    LineLayout &layout(int i);
    // Lines that take no room, because a callout is folded or the properties
    // or a table stand in their place.
    bool hidden(int line) const;

    ZPos cursor() const { return caret; }
    ZPos selectionAnchor() const { return anchor; }
    void select(ZPos anchor, ZPos cursor);
    QRectF cursorRect(ZPos position);
    ZPos hit(QPointF point);
    double pageWidth() const { return qBound(1., width() - 32., double(look->lineWidth)); }
    double left() const
    {
        return qMax(
            0., (width() - pageWidth()) / 2. + qBound(0., (width() - pageWidth() - 32) / 2., 10.));
    }
signals:
    void noteChanged();
    void styleChanged();
    void contentYChanged();
    void contentHeightChanged();
    void headerHeightChanged();
    void showMarkersChanged();
    void readingChanged();
    void linkClicked(const QString &target, bool wiki);
    void menuWanted(QPointF point);
    void cursorMoved();
    void documentUpdated(ZChange);
    void settingsChanged();
    void wheelSettingsChanged();
    void vaultRootChanged();
    void showAuthorsChanged();
    void hoveredAuthorChanged();
    void cursorAuthorChanged();
    void inspectAuthor();
    void activeConflictIdChanged();
    void showConflictLeadOutChanged();
    void conflictAnchorsChanged();

protected:
    void keyPressEvent(QKeyEvent *) override;
    void inputMethodEvent(QInputMethodEvent *) override;
    void focusOutEvent(QFocusEvent *) override;
    void mousePressEvent(QMouseEvent *) override;
    void mouseMoveEvent(QMouseEvent *) override;
    void mouseReleaseEvent(QMouseEvent *) override;
    void mouseUngrabEvent() override;
    void hoverMoveEvent(QHoverEvent *) override;
    void hoverLeaveEvent(QHoverEvent *) override;

    void itemChange(ItemChange, const ItemChangeData &) override;
    void geometryChange(const QRectF &, const QRectF &) override;
    void updatePolish() override;
    QSGNode *updatePaintNode(QSGNode *, UpdatePaintNodeData *) override;
    void wheelEvent(QWheelEvent *) override;

private:
    bool editing = false, closeBrackets = true, centerCursor = false, lineNumbers = false, blink = true;
    int tabSize = 2;
    double desiredX = -1;
    QTimer flash, dragTimer;
    // The place in the text that was pressed, how often in a row, and the letter,
    // word or line there. Words and lines are selected whole.
    ZPos pressed{ };
    int clicks = 0;
    std::pair<ZPos, ZPos> grip;
    QElapsedTimer sincePress;
    QPointF lastPress, dragPoint;
    bool held = false;
    // The link that is under the pressed button, and the time since it was followed.
    Note::Link pressedLink;
    QElapsedTimer sinceLink;
    static void installAccessibility();
    friend class AccessibleEditor;
    void setupInput();
    void drag();
    void letGo();
    std::pair<ZPos, ZPos> unit(ZPos);
    void move(ZPos, bool extend, bool vertical = false);
    ZPos step(bool forward, bool word);
    ZPos stepInLine(bool forward, bool word) const;
    ZPos stepInTable(bool forward, bool word);
    std::pair<ZPos, ZPos> wordRange(ZPos) const;
    void leaf(QKeyEvent *);
    ZPos vertical(int direction);
    ZPos endOf(int line) const;
    void replace(ZPos, ZPos, const QString &, bool separate = true);
    void insert(const QString &, bool separate = true);
    // Like replace(), and what stands in a table stays in its cell.
    void put(ZPos, ZPos, const QString &, bool separate);
    void enter();
    void indent(bool reverse);
    void typed(const QString &text);
    void erase(bool forward, bool word);
    void history(bool redo);
    void finishComposition();

    struct Picture {
        struct Row { QString text; QList<ZSpan> spans; };
        QList<Row> excerpt;
        QImage pixels;
        bool worker = false;
    };
    QCache<QString, Picture> pictures{ 64 * 1024 * 1024 };
    QSet<QString> loading;
    QString vaultRoot, language;
    int generation = 0;
    QHash<int, double> horizontal;
    struct Columns {
        double overflow = 0;
        QList<double> widths;
        QList<Qt::Alignment> sides;
    };
    QHash<int, Columns> tables;
    struct Need {
        double word, all;
        bool formula, empty, number;
    };
    QHash<QString, QList<Need>> measured;
    const QList<Need> &needs(int line, bool header);
    const Columns &columns(int first);
    // A line that stands in its table, with the cursor or without it. The line
    // under the head has no room, so with the cursor in it the table is text.
    bool isRow(int line) const;
    bool isText(const ZBlock &b) const { return b.kind == ZTable && shown == int(b.first) + 1; }
    int cellOf(ZPos) const;
    ZPos inCell(ZPos) const;
    std::pair<int, int> cellRange(ZPos) const;
    const TextPart &cellPart(const LineLayout &, int col) const;
    const TextPart &cellUnder(const LineLayout &, double x) const;
    QRectF cellRect(ZPos);
    void goToCell(int line, int cell, bool end);
    void nextCell(bool back);
    void nextRow();
    bool emptyAt(int line) const;
    ZPos overBar(ZPos, bool forward) const;
    void replaceInCell(ZPos, ZPos, const QString &, bool separate);
    void replaceCells(ZPos, ZPos, const QString &, bool separate);
    bool eraseInTable(bool forward, bool word);
    void eraseBeside(bool forward);
    bool passBar(const QString &typed);
    QString emptied(ZPos a, ZPos b, const QString &typed = { }, int *column = nullptr) const;
    void prepareBlock(LineLayout &, int);
    void prepareTable(LineLayout &, int);
    void prepareImage(LineLayout &);
    void prepareProperties(LineLayout &);
    static int propertyAt(const LineLayout &, QPointF);
    void paintBox(const LineLayout &, const std::function<void(QRectF, QColor)> &rect,
        const std::function<void(QRectF, const QImage &)> &image);
    // The first lines of the callouts that were opened or closed by hand.
    std::map<int, bool> folds;
    bool closed(const ZBlock &) const;
    void fold(int first, bool close, bool moves = false);
    // A callout that was opened or closed by hand. The lines below it slide to
    // their place, over its lines or away from them.
    struct Slide {
        int head = -1, next = 0;
        double from = 0;
    } slide;
    WheelMotion wheel;
    int wheelDuration = 0;
    double scrollSpeed = 1;
    QVariantAnimation slip, tick;
    int motion = 0, ticked = -1;
    void settle();
    bool sliding(int line) const { return slide.head >= 0 && line > slide.head && line < slide.next; }
    double drop() const;
    QImage taskIcon(const LineLayout &, int) const;
    void openAt(int line);
    QRectF chevron(const LineLayout &) const;
    mutable std::optional<QList<Note::Property>> properties;
    bool stripShown() const;
    // The line that shows its signs. It is the one with the cursor, but while the
    // mouse button is down everything keeps its shape, or the text would move away
    // under the pointer. -1 after a selection that has left the line.
    int shown = 0, shownCell = -1;
    void show(int line);
    bool reading = false;
    bool inside(const ZBlock &b) const { return shown >= int(b.first) && shown < int(b.first + b.count); }
    void giveRoom();
    struct ScrollRange {
        double low = 0, high = 0;
    };
    ScrollRange scrollLine(int line, double dx, double x = -1);
    QSGNode *paintBlock(QSGNode *, const LineLayout &, int);
    enum class Button { None, Fold, Copy, Task };
    Button buttonAt(QPointF);
    bool clickBlock(QPointF);
    QList<LineAuthor> lineAuthors;
    bool showAuthorMarks = true;
    int hoveredMarkLine = -1;
    QRectF hoveredMarkBox, cursorMarkBox;
    QHash<quint64, QImage> hatchCache;
    double hatchRatio = 0, lastMarkX = -20.;
    QColor hatchColor, hatchSoftColor;
    int authorMarkKind(int line) const;
    double authorMarkX() const;
    int adjacentVisible(int line, int step) const;
    QImage authorHatch(int height, int kind);
    void updateAuthorFocus();
    void clearHoveredAuthor();
    void invalidateAuthorLines(int first, int last);
    QList<ConflictMark> conflictMarks;
    QString activeConflict;
    bool conflictLead = false;
    QVariantList anchors;
    QList<LineConflict> conflictsForLine(int line) const;
    static constexpr double conflictEdge = 3;
    QList<QRectF> conflictRows(const LineLayout &l, int from, int to) const;
    QImage badge(QSizeF size, QColor color) const;
    void updateConflictAnchors();
    Note *doc = nullptr;
    EditorStyle defaults;
    EditorStyle *look = &defaults;
    Heights heights;
    std::map<int, LineLayout> cache;
    quint64 revision = 0;
    int built = 0, lastVisible = -1;
    double scroll = 0, header = 0, knownHeight = 0;
    bool sourceView = false;
    ZPos anchor{ }, caret{ };
    QString composition;
    int preeditCursor = 0;
    QRectF caretBox;
    double estimate() const { return look->bodySize * look->lineHeight + look->paragraphGap; }
    double y(int line) const
    {
        return header + heights.top(line) - scroll + (slide.head >= 0 && line >= slide.next ? drop() : 0);
    }
    void reset();
    void refresh();
    void documentChanged(ZChange);
    ZPos valid(ZPos) const;
    void reveal();
};
