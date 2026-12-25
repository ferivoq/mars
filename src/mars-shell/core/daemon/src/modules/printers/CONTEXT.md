# printers

Settings > Printers (INTERFACE 3.25j). Everything goes through CUPS's own tools, so core holds
no IPP client. Facts the code can't show:

- CUPS is socket activated on its domain socket only. `lpstat`, `lpoptions`, `lp` and `cancel`
  use that socket and wake it; `ipptool` takes a URI and reaches `localhost:631` over TCP, which
  nothing listens on while the scheduler sleeps (after a minute idle, since Mars turns its website
  off: `root/etc/mars/printing`). So every `ipptool` call to the scheduler comes
  after a call over the socket (`lpstat -l -e` in a scan and before subscribing). A new one has
  to keep that order.
- `lpstat -l -e` lists queues and also what DNS-SD finds, and only the latter's names are
  usable: a found printer has no queue until something asks for one. `lpoptions -p NAME -l`
  makes CUPS's temporary queue, whose `device-uri` is already resolved. Don't resolve the
  `dnssd://` name ourselves: a printer this machine announces (USB, through `ipp-usb`) has the
  host name of Avahi's settings, which nothing resolves, and CUPS alone turns it into
  `localhost`. A `localhost` device is how a USB printer is told apart.
- `ipptool -j` leaves out the brackets between two groups of the same kind (two jobs run into
  each other), so its whole output isn't JSON. Each attribute is, so they are read one by one,
  and a name that comes again starts the next group. Its plain output is no way out: it doesn't
  escape commas inside a list. Our own `.test` files ask only for what is used; CUPS's
  `get-printer-attributes.test` is a conformance test and fails printers that work.
- `lpoptions` reads the whole `~/.cups/lpoptions`, looks for printers for a second, then writes it
  all back with no lock, so every write goes through `OptionsFile`, one at a time. It also says
  nothing and writes nothing when CUPS has no queue at all; asking for the printer's options first
  makes its temporary queue.
- Live state, supplies and the printer's own picture are asked of the device itself: a queue
  only learns them while a job runs. A queue CUPS itself stopped counts as well: the printer can be
  ready while its queue takes no jobs.
- The picture is a PNG a device on the network hands over, over a certificate nobody signed
  (`curl --insecure`). It is kept only up to 1 MiB and 1024 px a side.
- The default printer follows the last one printed to. CUPS tells of a new job over D-Bus only
  to a subscription, made once (lease 0: it never ends; print applets have their own
  that do end) and marked in the state folder; opening
  the page makes it again if it is gone. Only the live core listens.
- Paper, sides and colour are the user's own CUPS options (`lpoptions`), which print dialogs
  read: no password.
- Adding by address and removing are `/usr/lib/mars/root/printing` through pkexec, an admin
  every time.
- Nothing is read unless the topic is followed.
