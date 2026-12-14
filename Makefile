PREFIX             ?= /usr/local
BINDIR             ?= $(PREFIX)/bin
BASH_COMPLETION_DIR ?= $(PREFIX)/share/bash-completion/completions
FISH_COMPLETION_DIR ?= $(PREFIX)/share/fish/vendor_completions.d
BIN                := target/release/cstar-tracker

.PHONY: all build check test lint install install-only install-completions uninstall clean run doctor

all: build

doctor:
	bash scripts/check-deps.sh

build:
	cargo build --release

check:
	cargo check

test:
	cargo test

lint:
	cargo clippy --all-targets -- -D warnings

# Build as yourself, then elevate only the copy:
#   make build && sudo make install-only
# For a user-local prefix no root is needed:
#   make install PREFIX=$(HOME)/.local
install: build install-only

# Only copies already-built files; safe under sudo (no toolchain needed).
install-only: install-completions
	@test -x "$(BIN)" || { echo "error: $(BIN) missing - run make build first" >&2; exit 1; }
	install -d "$(DESTDIR)$(BINDIR)"
	install -m 0755 "$(BIN)" "$(DESTDIR)$(BINDIR)/cstar-tracker"

install-completions:
	install -d "$(DESTDIR)$(BASH_COMPLETION_DIR)" "$(DESTDIR)$(FISH_COMPLETION_DIR)"
	install -m 0644 completions/cstar-tracker.bash "$(DESTDIR)$(BASH_COMPLETION_DIR)/cstar-tracker"
	install -m 0644 completions/cstar-tracker.fish "$(DESTDIR)$(FISH_COMPLETION_DIR)/cstar-tracker.fish"

uninstall:
	rm -f "$(DESTDIR)$(BINDIR)/cstar-tracker"
	rm -f "$(DESTDIR)$(BASH_COMPLETION_DIR)/cstar-tracker"
	rm -f "$(DESTDIR)$(FISH_COMPLETION_DIR)/cstar-tracker.fish"

clean:
	cargo clean

run:
	cargo run --
