#include "processenv.h"
#include <QString>
#include <QtGlobal>

// The dock starts each Quickshell with MALLOC_CONF set for its jemalloc
// (src/stack_runtime.rs, MALLOC_CONF) and SURFBOARD_MALLOC_CONF=1 to mark it
// as ours. jemalloc reads it once, when the process allocates first, long
// before this module loads. Files and apps opened from a stack (KIO starts
// them from this process) must not inherit our allocator tuning, so drop it
// here. A MALLOC_CONF the user set themselves carries no mark and stays.
void surfboard::dropDockMallocConf() {
    if (qEnvironmentVariable("SURFBOARD_MALLOC_CONF") != QLatin1String("1")) return;
    qunsetenv("MALLOC_CONF");
    qunsetenv("SURFBOARD_MALLOC_CONF");
}

namespace {
void dropOnLoad() { surfboard::dropDockMallocConf(); }
}
Q_CONSTRUCTOR_FUNCTION(dropOnLoad)
