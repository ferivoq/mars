PREFIX           ?= /usr
DESTDIR          ?=
CARGO_TARGET_DIR ?= $(or $(XDG_CACHE_HOME),$(HOME)/.cache)/mars/ext-$(ID)-target
PROGRAM           = $(CARGO_TARGET_DIR)/release/mars-ext-$(ID)
SHARE_DIR         = $(PREFIX)/share/mars/extensions/$(ID)
LIB_DIR           = $(PREFIX)/lib/mars/extensions/$(ID)
ICON_DIR          = $(PREFIX)/share/icons/hicolor
DRAWN_ICONS       = $(wildcard icons/*.svg)
PICTURE_ICONS     = $(wildcard icons/*.png)

all: program

program:
	cargo build --release --locked --target-dir $(CARGO_TARGET_DIR)

check:
	python3 ../../mars-shell/tools/extensioncheck.py share

install: program check
	install -C -Dm755 $(PROGRAM) $(DESTDIR)$(LIB_DIR)/run
	install -C -Dm644 -t $(DESTDIR)$(SHARE_DIR) $(filter-out share/CONTEXT.md,$(wildcard share/*))
	$(if $(DRAWN_ICONS),install -C -Dm644 -t $(DESTDIR)$(ICON_DIR)/scalable/apps $(DRAWN_ICONS))
	$(if $(PICTURE_ICONS),install -C -Dm644 -t $(DESTDIR)$(ICON_DIR)/128x128/apps $(PICTURE_ICONS))

dev-install: program check
	mkdir -p $(dir $(SHARE_DIR)) $(LIB_DIR) $(ICON_DIR)/scalable/apps $(ICON_DIR)/128x128/apps
	ln -sfnT $(CURDIR)/share $(SHARE_DIR)
	install -C -m755 $(PROGRAM) $(LIB_DIR)/run.new && mv -f $(LIB_DIR)/run.new $(LIB_DIR)/run
	$(if $(DRAWN_ICONS),ln -sfn -t $(ICON_DIR)/scalable/apps $(abspath $(DRAWN_ICONS)))
	$(if $(PICTURE_ICONS),ln -sfn -t $(ICON_DIR)/128x128/apps $(abspath $(PICTURE_ICONS)))

.PHONY: all program check install dev-install
