/* Leak detection off at build time (SPEC 6.2 item 15): leaks are not the bug class fuzzed here;
 * ASan's memory-safety checks stay on. Linked into every fuzz binary by mayhem/build.sh. */
int __lsan_is_turned_off(void) { return 1; }
