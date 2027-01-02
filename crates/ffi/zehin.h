// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

// Formula commands and their font names are borrowed only during the callback.
typedef struct {
    double width, above, below;
} ZMathSize;
enum ZMathKind { ZGlyph, ZMathRule, ZRectangle, ZPath, ZMove, ZLine, ZQuad, ZCubic, ZClose };
typedef struct {
    uint32_t kind, code;
    const uint8_t *font;
    size_t length;
    double values[6];
    float rgba[4];
} ZMathOp;
bool z_formula(const uint8_t *, size_t, bool, double weight, void *, bool (*)(void *, uint32_t, ZMathSize *),
    bool (*)(void *, const ZMathOp *), ZMathSize *);

// Each handle has one owner. Copy borrowed results before the next call on it.
// Text is UTF-8, lengths are bytes, columns count UTF-16 units.
typedef struct ZNote ZNote;
typedef struct ZWordBatch ZWordBatch;
typedef struct ZDraft ZDraft;
typedef struct ZVault ZVault;
typedef struct ZWatch ZWatch;
typedef struct { const uint8_t *ptr; size_t len; } ZText;
typedef struct { size_t line, col; } ZPos;
typedef struct { size_t first, removed, added; ZPos cursor; } ZChange;
// `quote` is set for a line in a quote, `kind` then says what is in it. In a
// callout, `first` and `count` are the lines of the whole box.
typedef struct { uint8_t kind, level; bool checked, quote; uint8_t callout, fold; uint32_t prefix, first, count, mathFirst, mathCount; } ZBlock;
// The values are separated by line breaks. `line` holds the last of them.
typedef struct { ZText name, values; uint32_t line; bool list; } ZProperty;
typedef struct { uint32_t from, to; uint16_t style; } ZSpan;
typedef struct { const ZSpan *ptr; size_t len; } ZSpans;
typedef struct { ZText target; bool wiki; } ZLinked;
typedef struct { uint8_t kind; bool saved; ZChange change; ZText copy; } ZOutside;
typedef struct { ZText path, name; uint32_t depth; bool is_dir, hidden; } ZEntry;
typedef struct { ZText id, name, from; uint64_t deleted_ms; } ZTrashed;
typedef struct { ZText text; bool ok; } ZAnswer;

enum ZKind { ZTextBlock, ZHeading, ZBullet, ZNumber, ZTask, ZQuote, ZFence, ZCode, ZRule, ZTable, ZImage, ZMeta };
enum ZCallout { ZNoCallout, ZNoteBox, ZAbstract, ZInfo, ZTodo, ZTip, ZImportant, ZSuccess, ZQuestion, ZWarning, ZFailure, ZDanger, ZBug, ZExample, ZQuoteBox };
enum ZFold { ZNoFold, ZOpen, ZClosed };
enum ZStyle { ZMarker=1, ZBold=2, ZItalic=4, ZStrike=8, ZHighlight=16, ZInlineCode=32, ZLink=64, ZTag=128, ZMath=256, ZDisplay=512 };
enum ZResult { ZError, ZSame, ZMerged, ZConflict, ZMissing, ZPending };
enum ZName { ZValid, ZEmpty, ZReserved, ZTaken };

// Last failure on this thread. Failed opens and failed path operations return null.
int z_command(void);
ZText z_error(void);
// Question and answer are JSON. `accept` does it, and answers with the note to
// show first. Valid until the next call on this thread.
ZAnswer z_first_day(ZText wish, bool accept);
// Snapshot a prepared note on its thread. Keep the clean base and the
// latest editor text alive until the worker returns. Free on either thread.
typedef struct ZMemoryText ZMemoryText;
ZMemoryText *z_note_memory_text(const ZNote *);
void z_memory_text_close(ZMemoryText *);

// Worker only. Absolute root and state, relative Markdown note, zero-based
// lines and half-open UTF-16 columns. See docs/memory.md for JSON fields.
// Copy the answer before the next answer on this thread. Null current reads
// disk. Save and collect both notes before a decision or a restore.
ZAnswer z_memory_authors(ZText root, ZText state, ZText note,
                         const ZMemoryText *base, const ZMemoryText *current);
ZAnswer z_memory_changes(ZText root, ZText state, ZText query);
ZAnswer z_memory_restore(ZText root, ZText state, ZText change);
ZAnswer z_memory_conflicts(ZText root, ZText state, ZText query);
ZAnswer z_memory_decisions(ZText root, ZText state, ZText query);
ZAnswer z_memory_decide(ZText root, ZText state, ZText choice);
ZAnswer z_memory_review(ZText root, ZText state, int32_t mode); // -1 read, 0 off, 1 on

bool z_agents_ask(ZText root);
bool z_agents_need(ZText root, ZText folder); // it holds the rules or the note about the owner
// Called once, on the thread that failed, right before the program ends.
typedef void (*ZPanicCallback)(ZText file, uint32_t line);
void z_on_panic(ZPanicCallback);
ZNote *z_note_open(ZText path, ZText state);
void z_note_close(ZNote *);
void z_note_prepare_for_editing(ZNote *);
size_t z_note_line_count(const ZNote *);
ZText z_note_line(const ZNote *, size_t);
ZText z_note_slice(ZNote *, ZPos, ZPos);
void z_excerpt(ZText, ZText heading, void *, void (*)(void *, ZText, ZSpans));
void z_math_ranges(ZText, void *, void (*)(void *, uint32_t, uint32_t));
ZBlock z_note_block(const ZNote *, size_t);
ZSpans z_note_spans(ZNote *, size_t);
// Where the link at this place leads, or an empty target. `wiki` if it names a
// note, as in [[note]].
ZLinked z_note_link(ZNote *, ZPos);
// Reads the front matter. None if it has something in it that these could not
// show. Only until the next change of the note.
size_t z_note_property_count(ZNote *);
ZProperty z_note_property(ZNote *, size_t);
size_t z_note_words(const ZNote *);
// Null when z_note_words is ready. The batch owns its text and can be counted
// on another thread. Accept it on the note's thread, then close it.
ZWordBatch *z_note_word_batch(const ZNote *);
void z_word_batch_count(ZWordBatch *);
void z_note_accept_words(const ZNote *, const ZWordBatch *);
void z_word_batch_close(ZWordBatch *);
bool z_note_dirty(const ZNote *);
bool z_note_recovered(const ZNote *);
bool z_note_recovery_damaged(const ZNote *);
bool z_note_read_only(const ZNote *);
bool z_note_can_undo(const ZNote *);
bool z_note_can_redo(const ZNote *);
void z_note_break_undo(ZNote *);
ZChange z_note_undo(ZNote *);
ZChange z_note_redo(ZNote *);
ZChange z_note_replace(ZNote *, ZPos, ZPos, ZText);
// Puts text back that another program removed after the version was saved.
// What is in the note now stays. False if the version cannot be read.
bool z_note_bring_back(ZNote *, ZText version, ZChange *);
// Replaces the text of the second note, line endings included.
ZChange z_note_copy(const ZNote *from, ZNote *to);
ZChange z_note_toggle_task(ZNote *, size_t);
void z_note_moved(ZNote *, ZText);
ZText z_note_journal_error(ZNote *);
// Saving and checking the file run on a thread of the note. z_note_start only
// hands over a copy of the text; a second request follows the running one.
// The callback comes from another thread when there is something to collect or
// the journal error has changed. It must not call into the note itself.
// z_note_close waits for the running operation.
typedef void (*ZReady)(void *context);
void z_note_on_ready(ZNote *, ZReady, void *context);
void z_note_start(ZNote *, bool save); // false only looks for outside changes
bool z_note_busy(const ZNote *);
// ZPending if nothing has finished, which never happens to a busy note with
// `wait`. `saved` says that the text given to the save is in the file.
ZOutside z_note_collect(ZNote *, bool wait);
ZText z_note_take_conflict(ZNote *);
ZText z_note_take_removed_version(ZNote *);
// The offer to bring this version back is made again until it is answered.
// Take the next removed version afterwards: there can be more than one.
void z_note_answered(ZNote *, ZText version);
// A draft was found that belongs to an earlier file of this name.
bool z_note_draft_left(const ZNote *);
// After a note or a folder of notes has been moved. The paths are absolute.
bool z_history_move(ZText state, ZText from, ZText to);
// The callbacks run synchronously. Copy the strings before returning.
// Each draft belongs to the receiver until z_draft_close.
typedef void (*ZVersionCallback)(void *, ZText path);
typedef void (*ZDraftCallback)(void *, ZDraft *, ZText path, ZText text);
bool z_note_saved_versions(const ZNote *, ZVersionCallback, void *);
bool z_note_recoveries(ZText state, ZDraftCallback, void *);
bool z_draft_detached(const ZDraft *); // another file has the name now
bool z_draft_recover(const ZDraft *, ZText destination);
void z_draft_close(ZDraft *);
// Changed lines from the last collected operation, in descending order.
size_t z_note_disk_change_count(const ZNote *);
ZChange z_note_disk_change(const ZNote *, size_t index);
ZPos z_note_map_position(const ZNote *, ZPos);

ZVault *z_vault_open(ZText root);
void z_vault_close(ZVault *);
size_t z_vault_count(const ZVault *);
ZEntry z_vault_entry(ZVault *, size_t);
int32_t z_vault_refresh(ZVault *); // ZError, ZSame or ZMerged (list changed)
uint8_t z_vault_check_name(const ZVault *, ZText dir, ZText name);
ZText z_vault_find(ZVault *, ZText name, ZText from, bool wiki);
ZText z_vault_fold(ZVault *, ZText);
ZText z_vault_new_note(ZVault *, ZText dir, ZText name);
ZText z_vault_new_folder(ZVault *, ZText dir, ZText name);
bool z_vault_hide(ZVault *, ZText folder, bool yes); // from agents
ZText z_vault_rename(ZVault *, ZText path, ZText name);
ZText z_vault_move_to(ZVault *, ZText path, ZText dir);
ZTrashed z_vault_trash(ZVault *, ZText path);
size_t z_vault_trash_count(ZVault *); // refresh the trash before indexing
ZTrashed z_vault_trashed(ZVault *, size_t);
ZText z_vault_restore(ZVault *, ZText id);
bool z_vault_erase(ZVault *, ZText id);

// One index per worker. The callback is synchronous and returns true to
// cancel. A result owns its strings and marks, independent of the index.
typedef struct ZIndex ZIndex;
typedef struct ZResults ZResults;
typedef bool (*ZStop)(void *);
typedef struct {
    ZText path, text;
    int32_t line; // -1 for a note
    size_t more;
    uint32_t from, to; // columns in the whole line
    const uint32_t *marks;
    size_t count; // columns in the excerpt, two per match
} ZRow;
typedef struct { size_t count, notes, lines, first, suffix; bool same_keys; } ZChanges;
ZIndex *z_index_open(ZText root, ZText state);
void z_index_close(ZIndex *);
bool z_index_refresh(ZIndex *, ZStop, void *);
// Expanded paths are separated by NUL. A cancelled query returns null.
ZResults *z_index_search(ZIndex *, ZText query, ZText expanded, ZStop, void *);
ZResults *z_index_links(ZIndex *, ZText path, ZStop, void *);
void z_results_close(ZResults *);
ZRow z_results_row(const ZResults *, size_t);
ZChanges z_results_changes(const ZResults *, const ZResults *previous);

// Called on a worker thread. Copy paths before returning. Close joins the worker.
typedef void (*ZCallback)(void *context, const ZText *paths, size_t count);
ZWatch *z_watch_open(ZText root, ZCallback callback, void *context);
void z_watch_close(ZWatch *);

#ifdef __cplusplus
}
#endif
