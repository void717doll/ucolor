DESTDIR =
PREFIX = /usr/local
CARGO_FLAGS =
ROOT = $(DESTDIR)$(PREFIX)

.PHONY: all install help package tarball deb rpm

all:
	cargo build --release $(CARGO_FLAGS)

install: all
	mkdir -p "$(ROOT)/bin"
	install -m755 "target/$${CARGO_BUILD_TARGET:+$$CARGO_BUILD_TARGET/}release/xcolor" "$(ROOT)/bin/xcolor"
	ln -sf xcolor "$(ROOT)/bin/ucolor"
	set -e; man="$(ROOT)/share/man/man1"; \
	if [ "$$(uname -s)" = OpenBSD ]; then man="$(ROOT)/man/man1"; fi; \
	mkdir -p "$$man"; \
	install -m644 man/ucolor.1 "$$man/ucolor.1"
	set -e; if [ "$$(uname -s)" != Darwin ]; then \
		icons="$(ROOT)/share/icons/hicolor"; \
		mkdir -p "$(ROOT)/share/applications" "$$icons/scalable/apps"; \
		install -m644 extra/ucolor.desktop "$(ROOT)/share/applications/ucolor.desktop"; \
		install -m644 extra/icons/ucolor.svg "$$icons/scalable/apps/ucolor.svg"; \
		install -m644 extra/icons/ucolor-tray.svg "$$icons/scalable/apps/ucolor-tray.svg"; \
		for size in 16 24 32 48 256 512; do \
			dir="$$icons/$${size}x$${size}/apps"; \
			mkdir -p "$$dir"; \
			install -m644 "extra/icons/xcolor-$$size.png" "$$dir/xcolor.png"; \
		done; \
	fi

package tarball:
	case "$$(uname -s)" in \
		Darwin) make all && bash packaging/macos.sh ;; \
		Linux) bash packaging/linux.sh $@ ;; \
		*BSD|DragonFly) sh packaging/bsd.sh ;; \
		*) echo "Unsupported packaging system" >&2; exit 1 ;; \
	esac

deb rpm:
	bash packaging/linux.sh $@

help:
	@echo "Available make targets:"
	@echo "  all      - Build xcolor (default)"
	@echo "  install  - Install xcolor, ucolor and the ucolor manual"
	@echo "  package  - Build packages for this system in dist/"
	@echo "  tarball  - Build a Linux or BSD archive"
	@echo "  deb, rpm - Build one Linux package"
	@echo "  help     - Print this help"
