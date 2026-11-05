#pragma once

namespace surfboard {
// Drops the MALLOC_CONF the dock set for this Quickshell's jemalloc, once it
// has been read (processenv.cpp). Runs when the module's library loads.
void dropDockMallocConf();
}
