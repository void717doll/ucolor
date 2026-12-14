DESTDIR =
PREFIX = /usr/local
CARGO_FLAGS =
ROOT = $(DESTDIR)$(PREFIX)
SYSTEM := $(shell uname -s)

.PHONY: all target/release/xcolor install help package tarball deb rpm

all: target/release/xcolor

target/release/xcolor:
	cargo build --release $(CARGO_FLAGS)

install: target/release/xcolor
	install -d "$(ROOT)/bin" "$(ROOT)/share/man/man1"
	install -m755 target/release/xcolor "$(ROOT)/bin/xcolor"
	ln -sf xcolor "$(ROOT)/bin/ucolor"
	install -m644 man/xcolor.1 "$(ROOT)/share/man/man1/xcolor.1"
	ln -sf xcolor.1 "$(ROOT)/share/man/man1/ucolor.1"
ifeq ($(SYSTEM),Linux)
	install -D -m644 extra/ucolor.desktop "$(ROOT)/share/applications/ucolor.desktop"
	install -D -m644 extra/icons/ucolor.svg "$(ROOT)/share/icons/hicolor/scalable/apps/ucolor.svg"
	for size in 16 24 32 48 256 512; do \
		install -D -m644 "extra/icons/xcolor-$$size.png" \
			"$(ROOT)/share/icons/hicolor/$${size}x$$size/apps/xcolor.png" || exit 1; \
	done
endif

ifeq ($(SYSTEM),Darwin)
package: target/release/xcolor
	bash packaging/macos.sh
else
package tarball deb rpm:
	bash packaging/linux.sh $@
endif

help:
	@echo "Available make targets:"
	@echo "  all      - Build xcolor (default)"
	@echo "  install  - Install xcolor, ucolor and manual pages"
	@echo "  package  - Build packages for this system in dist/"
ifeq ($(SYSTEM),Linux)
	@echo "  tarball, deb, rpm - Build one Linux package"
endif
	@echo "  help     - Print this help"
