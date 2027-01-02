/* Test-only platform boundary for the frozen runtime, never production. */
void *engine_get_module_handle_w(const unsigned short *);
void *engine_get_proc_address(void *, const char *);
unsigned int engine_get_current_thread_id(void);
void engine_active_player(void *, unsigned int *, unsigned int);
void engine_release_object(void *, void *);
