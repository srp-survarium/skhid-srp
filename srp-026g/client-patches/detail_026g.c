/* The squared distance within which grass_world::process_culling keeps a
 * patch's box center (detail_grass_distance, detail_026g.asm): the game's
 * 100 m in Normal (its constant at 0xA2DA30), 150 m in High; Maximum keeps
 * every patch, +inf. The float's bits: patch 307's tree walk goes no farther
 * (grass_culling.rs). */
extern unsigned int detail_state;
extern const unsigned int detail_grass_limit;

unsigned int detail_grass_kept_squared(void)
{
    switch (detail_state) {
    case 0: return *(const unsigned int *)0xa2da30;
    case 1: return detail_grass_limit;
    default: return 0x7f800000;
    }
}
