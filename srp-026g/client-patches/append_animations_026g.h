#ifndef APPEND_ANIMATIONS_026G_H
#define APPEND_ANIMATIONS_026G_H

#define PTR(at) (*(lj_u8 **)(at))
#define WORD(at) (*(lj_u32 *)(at))

/* Finalize each kit in roster order; later kits append without renumbering. */
APPEND_ANIMATIONS(lj_u8 *table, void (*append)(void *, void *),
                          int (*less)(void *, void *)) {
    lj_u8 *vector = table + 0xe044, *head = table + 0xe034;
    lj_u8 **begin = (lj_u8 **)PTR(vector);
    lj_u32 first = (lj_u32)(PTR(vector + 4) - PTR(vector)) / 4;
    for (lj_u8 *node = PTR(head + 4); node != head;) {
        lj_u8 *entry = node - 12;
        lj_u32 id = WORD(entry + 8);
        if (id >= first || begin[id] != entry) append(vector, entry);
        if (PTR(node + 8)) {
            node = PTR(node + 8);
            while (PTR(node + 4)) node = PTR(node + 4);
        } else {
            lj_u8 *parent = PTR(node);
            while (node == PTR(parent + 8)) {
                node = parent;
                parent = PTR(parent);
            }
            if (PTR(node + 8) != parent) node = parent;
        }
    }
    lj_u32 count = (lj_u32)(PTR(vector + 4) - PTR(vector)) / 4;
    for (lj_u32 i = first + 1; i < count; ++i) {
        lj_u8 *entry = begin[i];
        lj_u32 j = i;
        while (j > first && less(entry, begin[j - 1])) {
            begin[j] = begin[j - 1];
            --j;
        }
        begin[j] = entry;
    }
    for (lj_u32 i = first; i < count; ++i) WORD(begin[i] + 8) = i;
    table[0x10050] = 1;
}

#endif
