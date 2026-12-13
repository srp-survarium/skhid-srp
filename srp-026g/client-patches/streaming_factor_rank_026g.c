/* The ascending order of +0 and positive normal IEEE binary32 values is
 * exactly the unsigned order of their words. The array lives only until
 * calculate_streaming_texture_factor returns its element at floor(3*n/4). */
typedef unsigned int ratio_word __attribute__((may_alias));

static ratio_word median(ratio_word a, ratio_word b, ratio_word c)
{
    if (a < b) {
        if (b < c) return b;
        return a < c ? c : a;
    }
    if (a < c) return a;
    return b < c ? c : b;
}

/* Return zero for the engine's full sort, one with the rank in place. */
int select_streaming_factor(ratio_word *values, unsigned count)
{
    /* Small arrays cost little to sort. At this upper bound, 3*n fits in
     * 24 significand bits, even with the x87 control word set to single
     * precision. Its multiply by -0.75f and the following truncation give
     * exactly the same rank for all rounding modes. */
    if (count < 24 || count > (1u << 22)) return 0;

    /* Before moving anything, leave NaNs, negative zero, infinities,
     * subnormals (DAZ), or negatives to the native floating comparisons.
     * The only equal keys on the selection path are bit-identical. */
    for (unsigned i = 0; i < count; ++i) {
        ratio_word word = values[i];
        if (word && (word < 0x00800000u || word >= 0x7f800000u)) return 0;
    }

    unsigned rank = 3 * count / 4;
    unsigned first = 0, end = count;
    unsigned budget = 2 * (31 - __builtin_clz(count));
    while (end - first > 16) {
        /* Bound the work on a bad series of pivots. A permutation of these
         * safe words gives exactly the same result back in the stock sort. */
        if (budget-- == 0) return 0;
        ratio_word pivot = median(values[first], values[first + (end - first) / 2], values[end - 1]);
        unsigned left = first, right = end - 1;
        for (;;) {
            while (values[left] < pivot) ++left;
            while (values[right] > pivot) --right;
            if (left >= right) break;
            ratio_word tmp = values[left];
            values[left++] = values[right];
            values[right--] = tmp;
        }
        unsigned cut = right + 1;
        if (cut == end) return 0;
        if (rank < cut) end = cut;
        else first = cut;
    }
    for (unsigned i = first + 1; i < end; ++i) {
        ratio_word value = values[i];
        unsigned j = i;
        while (j > first && values[j - 1] > value) {
            values[j] = values[j - 1];
            --j;
        }
        values[j] = value;
    }
    return 1;
}
