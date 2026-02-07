.DEFAULT_GOAL := help

.PHONY: build test check clean install help

build: ## Build the project in release mode
	cargo build --release

test: ## Run all tests
	cargo test

check: ## Run clippy and format checks
	cargo clippy -- -D warnings
	cargo fmt --check

clean: ## Remove build artifacts
	cargo clean

install: build ## Install git-pin to cargo bin
	cargo install --path .

help: ## Show this help
	@grep -E '^[a-zA-Z_-]+:.*?## .*$$' $(MAKEFILE_LIST) | sort | awk 'BEGIN {FS = ":.*?## "}; {printf "\033[36m%-15s\033[0m %s\n", $$1, $$2}'
