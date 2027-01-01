// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once

#include <QString>

// Writes down where the app crashed, so that the next start can ask about it.
// The record has the version, the kind of error and the places in the program
// that led to it. It never has text, file names or the message of the error,
// which can quote a note.
namespace Crash
{
QString path();
void watch();
} // namespace Crash
