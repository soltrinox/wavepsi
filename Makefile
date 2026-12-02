PYTHON ?= python3
ARTIFACTS ?= artifacts
ifndef VERIFY_OUTPUT
VERIFY_OUTPUT := $(ARTIFACTS)/verification/$(shell printf '%s-%s' "$$(date -u +%Y%m%dT%H%M%SZ)" "$$$$")
endif
COMPANION_ZIP := $(ARTIFACTS)/wavepsi-companion-2026-11-01.zip

.PHONY: verify verify-sources verify-book verify-book-examples verify-prototype companion-zip verify-companion

verify: verify-book verify-book-examples verify-prototype

verify-sources:
	$(PYTHON) tools/source_bundle.py verify

verify-book: verify-sources
	$(PYTHON) book-companion/verify.py --output "$(VERIFY_OUTPUT)/book"

verify-book-examples:
	$(PYTHON) examples/book/overlap_tensors.py
	$(PYTHON) examples/book/field_convergence.py

verify-prototype: verify-sources
	$(PYTHON) prototype/verify.py --output "$(VERIFY_OUTPUT)/prototype"

companion-zip: verify-sources
	$(PYTHON) tools/source_bundle.py pack "$(COMPANION_ZIP)"

verify-companion: companion-zip
	$(PYTHON) tools/source_bundle.py verify-archive "$(COMPANION_ZIP)" "$(VERIFY_OUTPUT)/companion-zip"
