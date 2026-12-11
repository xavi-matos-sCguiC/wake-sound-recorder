# wake-sound: build and run the command-line tool.
# Works on Linux (Ubuntu), macOS, and Windows through Git Bash or MSYS2.
# Rust comes only from rustup (rule 23); every build checks the environment first.

SHELL := /bin/sh
BIN   := cli/target/release/wake-sound
IN    ?= samples/sample.wav
START ?= 0
END   ?=
OUT   ?= out
HP    ?= 0
RANGE := --start $(START) $(if $(END),--end $(END))

.PHONY: setup check-env build analyze spectrogram alarm process test clean

setup:
	@if ! command -v rustup >/dev/null 2>&1; then \
	  echo "Installing rustup (Windows: download rustup-init.exe from https://rustup.rs instead)"; \
	  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal; \
	  echo "Open a new shell, or run: . \"$${CARGO_HOME:-$$HOME/.cargo}/env\""; \
	else rustup toolchain install stable --profile minimal; fi

check-env:
	@sh scripts/check-env.sh

build: check-env
	cargo build --release --manifest-path cli/Cargo.toml

analyze: build
	$(BIN) analyze $(IN) $(RANGE)

spectrogram: build
	@mkdir -p $(OUT)
	$(BIN) spectrogram $(IN) $(RANGE) -o $(OUT)/spectrogram.png

alarm: build
	@mkdir -p $(OUT)
	$(BIN) alarm $(IN) $(RANGE) --highpass $(HP) -o $(OUT)/wake-sound.wav

# Everything at once: text report, JSON report, spectrogram and alarm file.
process: build
	@mkdir -p $(OUT)
	$(BIN) analyze $(IN) $(RANGE) | tee $(OUT)/report.txt
	$(BIN) analyze $(IN) $(RANGE) --json > $(OUT)/report.json
	$(BIN) spectrogram $(IN) $(RANGE) -o $(OUT)/spectrogram.png
	$(BIN) alarm $(IN) $(RANGE) --highpass $(HP) -o $(OUT)/wake-sound.wav

# Unit tests + every case in tests/cases.json. Add your own input:
#   make test TEST_IN=path/to.wav START=1.2 END=8 HP=150
test: check-env
	WAKE_TEST_INPUT="$(TEST_IN)" WAKE_TEST_START="$(START)" WAKE_TEST_END="$(END)" WAKE_TEST_HIGHPASS="$(HP)" \
	  cargo test --release --manifest-path cli/Cargo.toml -- --nocapture

clean:
	cargo clean --manifest-path cli/Cargo.toml
	rm -rf $(OUT)
