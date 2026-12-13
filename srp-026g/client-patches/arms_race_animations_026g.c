/* Use the late-join numbering for a ladder gun registered after world load. */
#include "engine_026g.h"
#include "late_join_runtime_026g.h"
#define APPEND_ANIMATIONS static inline void append_registered_animations
#include "append_animations_026g.h"

static void append(void *vector, void *entry) {
    engine_animation_vector_append(vector, &entry);
}

static int less(void *first, void *second) {
    return engine_animation_entry_less(first, second);
}

void arms_race_append_animations(struct animations_registry *table) {
    append_registered_animations((lj_u8 *)table, append, less);
}
