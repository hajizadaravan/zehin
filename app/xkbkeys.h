// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once

#include "keyboard.h"
#include <xkbcommon/xkbcommon.h>

// What the keys write in one layout of a keymap.
Keyboard::Keys xkbKeys(xkb_keymap *map, xkb_layout_index_t layout);
