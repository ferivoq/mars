# Build:   make
# Install: make install   (to $(DESTDIR)$(PREFIX)/lib/mars/plugins, PREFIX /usr unless given; safe while loaded)
# Test:    make test      (the font list, without Hyprland)
# Load:    hyprctl plugin load $MARS_PREFIX/lib/mars/plugins/mars-fonts.so
# Rebuild after every Hyprland update; a stale build refuses to load (no crash).

CXX      ?= g++
CXXFLAGS ?= -O2
CXXFLAGS += -shared -fPIC -std=c++2b -Wall -Wextra -s -I../shared
ifeq ($(CXX),g++)
    CXXFLAGS += --no-gnu-unique
endif
PKGS     = pixman-1 libdrm hyprland hyprgraphics libinput libudev wayland-server xkbcommon
FONTPKGS = pangocairo pangoft2 fontconfig
PREFIX  ?= /usr
DEST     = $(DESTDIR)$(PREFIX)/lib/mars/plugins

SRC := $(wildcard *.cpp)
HDR := $(wildcard *.hpp)
SHARED := $(wildcard ../shared/mars_hypr/*.hpp)

all: mars-fonts.so

HYPR_VERSION_H = /usr/include/hyprland/src/version.h
HYPR_STAMP     = .hyprland-version.h
$(shell cmp -s $(HYPR_VERSION_H) $(HYPR_STAMP) 2>/dev/null || cp $(HYPR_VERSION_H) $(HYPR_STAMP) 2>/dev/null)

mars-fonts.so: $(SRC) $(HDR) $(SHARED) Makefile $(wildcard $(HYPR_STAMP))
	$(CXX) $(CXXFLAGS) $(SRC) -o $@ `pkg-config --cflags $(PKGS) $(FONTPKGS)` `pkg-config --libs $(FONTPKGS)`

TESTFLAGS = -O1 -g -std=c++2b -Wall -Wextra
test/font_list_test: test/font_list_test.cpp font_list.cpp font_list.hpp Makefile
	$(CXX) $(TESTFLAGS) test/font_list_test.cpp font_list.cpp -o $@ `pkg-config --cflags --libs fontconfig hyprutils`

test: test/font_list_test
	./test/font_list_test

install: mars-fonts.so
	install -C -Dm755 mars-fonts.so $(DEST)/mars-fonts.so

clean:
	rm -f mars-fonts.so test/font_list_test $(HYPR_STAMP)

.PHONY: all install clean test
