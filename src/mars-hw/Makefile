# mars-hw: the hardware fixes, one mars-hw-ID package each (docs/adr/0003).
#   make install ID=galaxybook   that fix's files (files/ID) under $(DESTDIR)$(PREFIX), and the
#                                marker lib/mars/hw/fixes/ID that mars-system's hooks look for;
#                                its kernel parameters (lib/mars/hw/cmdline.d/ID.conf) also linked
#                                as /etc/cmdline.d/mars-hw-ID.conf, for a boot image that carries
#                                its own command line (mkinitcpio reads that folder)
#   make install-table           every fix's match (fixes/ID.toml) as share/mars/hw/ID.toml,
#                                which mars-system ships so the hw helper can read them anywhere
#   make ids                     the fixes, one id per line
#   make check                   every fix's file reads (the hw helper on an empty machine)
PREFIX ?= /usr
IDS = $(basename $(notdir $(wildcard fixes/*.toml)))

ids:
	@printf '%s\n' $(IDS)

check:
	python3 -I ../../root/etc/mars/hw --fixes fixes --sysroot /nonexistent matches

install:
	@[ -n "$(ID)" ] && [ -f fixes/$(ID).toml ] || { echo "make install ID=one of: $(IDS)" >&2; exit 2; }
	[ ! -d files/$(ID) ] || { cd files/$(ID) && find . -type f | while read -r f; do \
	  if [ -x "$$f" ]; then m=755; else m=644; fi; \
	  install -Dm$$m "$$f" "$(DESTDIR)$(PREFIX)/$${f#./}" || exit 1; \
	done; }
	install -d "$(DESTDIR)$(PREFIX)/lib/mars/hw/fixes"
	: >"$(DESTDIR)$(PREFIX)/lib/mars/hw/fixes/$(ID)"
	chmod 644 "$(DESTDIR)$(PREFIX)/lib/mars/hw/fixes/$(ID)"
	[ ! -f files/$(ID)/lib/mars/hw/cmdline.d/$(ID).conf ] || { \
	  install -d "$(DESTDIR)/etc/cmdline.d" && \
	  ln -sf "$(PREFIX)/lib/mars/hw/cmdline.d/$(ID).conf" "$(DESTDIR)/etc/cmdline.d/mars-hw-$(ID).conf"; }

install-table:
	for id in $(IDS); do install -Dm644 fixes/$$id.toml "$(DESTDIR)$(PREFIX)/share/mars/hw/$$id.toml"; done

.PHONY: ids check install install-table
