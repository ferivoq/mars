# package_energy

The one client of root's `mars-energy.socket` (`root/etc/mars/energy`), at
`run/mars/energy.sock` under the system root (`published_socket`). RAPL `energy_uj` is root-only
(Platypus, CVE-2020-8694) and core is never root, so no socket means no package watts. One
reading per connection; `PollLimit*` (10 per 2 s) holds every reader together (Activity, power,
camera, `mars-power-bench`) to five a second, far too slow for the attack. The reply is one line
per zone, `<zone> <name> <energy_uj> <max_energy_range_uj>`; only `package-*` zones count, and
`intel-rapl-mmio` ones drop when MSR ones exist (same package twice; AMD Zen is `intel-rapl` too).
The client waits 2.5 s, past the 2 s throttle window: a throttled connection waits in the backlog
until the window ends, and giving up sooner blanks the watts while still spending the budget.
`read_once` is the only call: it blocks (the root script answers in ~50 ms; every reader calls it
from a blocking thread) and returns when the reply came, the time power and camera divide by.
