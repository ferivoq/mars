ID                = sony-headphones
PREFIX           ?= /usr
DESTDIR          ?=
CARGO_TARGET_DIR ?= $(or $(XDG_CACHE_HOME),$(HOME)/.cache)/mars/ext-$(ID)-target
PROGRAM           = $(CARGO_TARGET_DIR)/release/mars-ext-$(ID)
SHARE_DIR         = $(PREFIX)/share/mars/extensions/$(ID)
LIB_DIR           = $(PREFIX)/lib/mars/extensions/$(ID)

all: program

program:
	cargo build --release --locked --target-dir $(CARGO_TARGET_DIR)

check:
	python3 ../../mars-shell/tools/extensioncheck.py share

install: program check
	install -C -Dm755 $(PROGRAM) $(DESTDIR)$(LIB_DIR)/run
	install -C -Dm644 -t $(DESTDIR)$(SHARE_DIR) $(filter-out share/CONTEXT.md,$(wildcard share/*))

dev-install: program check
	mkdir -p $(dir $(SHARE_DIR)) $(LIB_DIR)
	ln -sfnT $(CURDIR)/share $(SHARE_DIR)
	install -C -m755 $(PROGRAM) $(LIB_DIR)/run.new && mv -f $(LIB_DIR)/run.new $(LIB_DIR)/run

.PHONY: all program check install dev-install
