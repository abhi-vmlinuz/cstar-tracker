PREFIX ?= /usr/local
BINDIR ?= $(PREFIX)/bin
BIN    := target/release/cstar-tracker

.PHONY: all build check test lint install install-only uninstall clean run doctor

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

# Only copies the already-built binary; safe under sudo.
install-only:
	@test -x "$(BIN)" || { echo "error: $(BIN) missing - run make build first" >&2; exit 1; }
	install -d "$(DESTDIR)$(BINDIR)"
	install -m 0755 "$(BIN)" "$(DESTDIR)$(BINDIR)/cstar-tracker"

uninstall:
	rm -f "$(DESTDIR)$(BINDIR)/cstar-tracker"

clean:
	cargo clean

run:
	cargo run --
