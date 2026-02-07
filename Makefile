.DEFAULT_GOAL := help

.PHONY: build test check clean install install-man help

build: ## Build the project in release mode
	cargo build --release

test: ## Run all tests
	cargo test

check: ## Run clippy and format checks
	cargo clippy -- -D warnings
	cargo fmt --check

clean: ## Remove build artifacts
	cargo clean

MAN_DIR := $(HOME)/.local/share/man/man1

install: build install-man ## Install git-pin binary and man page
	cargo install --path .

install-man: build ## Install man page for git pin --help
	@mkdir -p $(MAN_DIR)
	@find target/release/build -name 'git-pin.1' -exec cp {} $(MAN_DIR)/git-pin.1 \;
	@echo "Installed man page to $(MAN_DIR)/git-pin.1"

help: ## Show this help
	@grep -E '^[a-zA-Z_-]+:.*?## .*$$' $(MAKEFILE_LIST) | sort | awk 'BEGIN {FS = ":.*?## "}; {printf "\033[36m%-15s\033[0m %s\n", $$1, $$2}'
