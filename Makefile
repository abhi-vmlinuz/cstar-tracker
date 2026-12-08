PREFIX ?= /usr/local
BINDIR ?= $(PREFIX)/bin
BIN    := target/release/cstar-tracker

.PHONY: all build check test lint install uninstall clean run

all: build

build:
	cargo build --release

check:
	cargo check

test:
	cargo test

lint:
	cargo clippy --all-targets -- -D warnings

# `sudo make install` for a system-wide binary, or
# `make install PREFIX=$(HOME)/.local` for a user-local one.
install: build
	install -d "$(DESTDIR)$(BINDIR)"
	install -m 0755 "$(BIN)" "$(DESTDIR)$(BINDIR)/cstar-tracker"

uninstall:
	rm -f "$(DESTDIR)$(BINDIR)/cstar-tracker"

clean:
	cargo clean

run:
	cargo run --
