// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once
#ifdef __linux__
#include <malloc.h>
#endif

// glibc keeps ever larger blocks for itself once it has seen them freed. An
// image or the index of a long note would then count as used until the end.
// With a fixed limit the large ones go back to the system at once.
inline void returnLargeBlocks()
{
#ifdef __GLIBC__
    mallopt(M_MMAP_THRESHOLD, 256 * 1024);
#endif
}
