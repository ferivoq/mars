# firewall

Settings > Firewall (INTERFACE 3.25d). Facts the code can't show:

- ufw's state is root's: `ufw status` needs root, and a rules file a user can read today may be
  root-only on another install. So every read and change goes to `/usr/lib/mars/root/firewall` over
  `/run/mars/firewall.sock` (`mars-firewall.socket`, one process per connection, `util/root_socket.rs`).
  The socket is open to every user: `status` answers anyone ("ok " and the state as JSON; a
  field core doesn't know is skipped, one it needs and doesn't get makes it unavailable), and
  the helper asks polkit about each change's caller itself (pkcheck on the peer's pid, start
  time and uid, held to the process by a pidfd), so polkit's ask is drawn by core's own agent.
  One request per step, a verb alone (`on`, `off`, `block`, `unblock`) or a verb and one line of
  JSON (`reach`, `trust`, `allow`...).
- Two layers: ufw holds what may come in at all, and the helper's own nftables table, which runs
  before ufw's, closes on public networks what is only for trusted ones. The table never opens
  anything. Which networks are trusted and which row is on where is root's
  (`/var/lib/mars/firewall-choices.json`, readable by root alone: saved Wi-Fi names are no other
  account's business), so `networks` is empty for anyone but the seat.
- The VPN's trusted Wi-Fi is the same list: modules/vpn/CONTEXT.md.
- Who may: `com.marslinux.firewall.protect` (on, block, whatever closes) is yes for the seat;
  `com.marslinux.firewall.open` (off, unblock, whatever opens, trusting a network) is yes for
  wheel at the seat (the rule in `root/etc/polkit-1/rules.d/50-mars-firewall.rules`, the same as
  mars-vpn's Local Network) and an admin's password for anyone else. A refusal or a dismissed ask
  comes back as "denied".
- A step already in effect answers "ok" without asking. `firewall.set` with both keys sends
  `blocked` first, so turning on and blocking never lets anything in between.
- Until the first choices are made (`decided`; the VPN module sends them, it holds the old list)
  there is no table, so every row reads open on both kinds and nothing counts as changed. A
  change made then makes the first choices too, and asks for what opening asks.
- Block all is one `deny in on + from any` rule at the top of ufw's rules, not a removal: every
  allowance stays and comes back with unblock. `+` (every interface) makes it a rule ufw tells
  apart from a plain `deny from any`, so unblocking never deletes the person's own. The helper
  finds it by that shape and leaves it out of the rows. `blocked` needs it first in each rules
  file ufw uses; first in only one (set while IPv6 was off) reads false, yet `unblock` deletes it
  and apply puts it first in the other, so the switch never claims a state ufw doesn't hold. A row's `place` ("On the hotspot") is the helper's: it knows
  which interface is the hotspot's.
- Settings has no switch for Block all any more; one left on from before shows as `blocked`.
- Changes run one at a time in the order they came; `changing` names what the running and the
  waiting ones change.
- The SSH row is listed only while something listens on its port: openssh is on every Mars, its
  server is off unless someone turned it on.
- What listens is read from `/proc/net/tcp` and `tcp6` every 2 s while the topic is followed (the
  kernel tells nobody when a socket starts to listen). Only a new socket of this person's makes
  core look through `/proc/*/fd` for the program that holds it. `shut_out` leaves out UDP (a
  socket waiting for an answer looks like one that serves), other accounts' programs (their files
  can't be read) and ports from 32768 up (the kernel hands those out for passing use).
- While no one follows the topic only one thing is watched: `/run/systemd/netif/links`, where
  networkd writes on every join. Three seconds after the last change core asks the helper where it
  is, and posts the new-network notice when something running is open on trusted networks and
  closed on this one. The network is remembered (`~/.local/state/mars/firewall-networks-asked`)
  only once it was asked about, and the notice goes when the network is left or trusted. The
  links' files are networkd's private format: only that they changed is used.
- Following the topic reads once and watches (config_watch.rs) `/etc/ufw`, where ufw writes
  `ufw.conf` and its rules files on every change however it was made (a terminal, the pacman hook
  for an app's allowance), `/etc/default/ufw` (IPv6 on or off changes what Block all needs), the
  choices and the links: a burst of writes is one read 150 ms after the first. Core's own change
  reads the state when the change is done, so what ufw writes meanwhile is no reason for another
  read: events are skipped while a change runs, a timed read waits until none does, and one due or
  in flight when a change starts is dropped.
- Core's waits sit a little past the helper's own limits, and name them: a change waits past
  `mars-firewall@.service`'s TimeoutStartSec (a password ask), a read past
  `mars-firewall.socket`'s PollLimitIntervalSec (a paused socket answers after it): the
  `READ_WITHIN` and `PASSWORD_ASK_WITHIN` every root socket shares (util/root_socket.rs).
- Routed is denied; the hotspot's forwarding on ap0 is a pair of route rules, and
  neither it nor the hotspot's own rule is a row: there is nothing to choose.
- The allowances Mars keeps (Mars Link, the hotspot's DHCP and DNS on ap0 and its forwarding,
  LocalSend and SSH while installed) are ufw app profiles and rules `/usr/lib/mars/root/firewall apply` puts in place
  (from root/apply.sh and the pacman hook), with ufw's first turning on (by apply, or by `on`
  before apply ever turned it on: one rule either way, the allowances first and ufw turned on
  only once every one is in place, else `on` answers which failed); the helper's docstring says
  which and why. Core only shows them.
- What the helper can't do reaches the page as a sentence, not its raw text:
  `RootFailure::is_not_set_up` (util/root_socket.rs) is "isn't set up yet" (`unavailable`), and
  the helper's own "ufw is not installed" is matched here. A connection reset before an answer
  is not "not set up": systemd also resets connections past the socket's MaxConnections, so a
  busy socket and a failed `mars-firewall@.service` both read "didn't answer" (`failed`), and
  the next read tries again.
- `MARS_SYSROOT` moves the socket and the watched folders for tests.
