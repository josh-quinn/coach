# One command per task; `make check` runs everything CI runs.
.PHONY: build test fmt fmt-check lint deny secrets workflows check hooks install uninstall

build:
	cargo build --locked

test:
	cargo test --locked

fmt:
	cargo fmt

fmt-check:
	cargo fmt --check

lint:
	cargo clippy --locked --all-targets -- -D warnings

deny:
	cargo deny check

secrets:
	gitleaks git --redact --no-banner .
	gitleaks dir --redact --no-banner .

workflows:
	actionlint
	shellcheck .githooks/*
	uvx zizmor@1.33.1 .

check: fmt-check lint test deny secrets workflows

hooks:
	git config core.hooksPath .githooks
	@echo "hooks enabled: commit-msg (Conventional Commits), pre-push (gitleaks)"

install:
	cargo install --path . --locked --force

uninstall:
	cargo uninstall coach
