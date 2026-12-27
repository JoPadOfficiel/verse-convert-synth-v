#!/usr/bin/env python3
"""Offline tests for the development importer qualification boundary."""
import importlib.util
import json
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location(
    "local_import", ROOT / "scripts/import-local-edition-contractions.py")
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)

class QualificationTest(unittest.TestCase):
    def test_only_exact_reviewed_readings_can_be_imported(self):
        probe = json.loads((ROOT / "docs/local-contractions/native-bank-probe.json").read_text())
        self.assertEqual(module.bank_qualification(probe, "jodí'o", "x o D i o"), "explicit_hint")
        self.assertEqual(module.bank_qualification(probe, "tendeu", "t e~ d e w"), "bank_dependent_alias")
        self.assertEqual(module.bank_qualification(probe, "'ne", "n ax"), "native_output_mismatch")
        self.assertIsNone(module.bank_qualification(probe, "jodí'o", "x o d i o"))
        self.assertIsNone(module.bank_qualification(probe, "unknown", "a"))
        self.assertIsNone(module.bank_qualification({"x": {"native_reference": "a", "reason": "guess"}}, "x", "a"))
        for observed in ("", "es/k es/o es/D es/i es/o", "pt/x pt/o pt/D pt/i pt/o"):
            altered = dict(probe["jodí'o"], observed=observed)
            self.assertIsNone(module.bank_qualification({"jodí'o": altered}, "jodí'o", "x o D i o"))
        altered = dict(probe["'ne"], reason="bank_dependent_alias")
        self.assertIsNone(module.bank_qualification({"'ne": altered}, "'ne", "n ax"))

    def test_ipa_rejects_unknown_phones_and_preserves_distinctions(self):
        self.assertEqual(module.source_phones("[xoˈð̞io]", "es"), "x o D i o")
        self.assertNotEqual(module.source_phones("/tẽˈdew/", "pt"), module.source_phones("/teˈdew/", "pt"))
        self.assertIsNone(module.source_phones("/n̩/", "de"))

if __name__ == "__main__":
    unittest.main()
