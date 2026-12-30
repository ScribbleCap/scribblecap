"""Validate the portable package against the published offline schema."""
import json
from pathlib import Path
import unittest

import yaml
from jsonschema import Draft202012Validator, ValidationError

ROOT = Path(__file__).resolve().parents[2]
PLUGIN = ROOT / "agent-plugin"
SCHEMA = json.loads(Path(__file__).with_name("plugin.schema.json").read_text())


class PluginTests(unittest.TestCase):
    def setUp(self):
        self.validator = Draft202012Validator(SCHEMA)
        self.manifest = json.loads((PLUGIN / "plugin.json").read_text())

    def test_manifest(self):
        Draft202012Validator.check_schema(SCHEMA)
        self.validator.validate(self.manifest)

    def test_wrong_version_rejected(self):
        self.manifest["$schema"] = "https://agent-plugins.org/schemas/99/plugin.schema.json"
        with self.assertRaises(ValidationError):
            self.validator.validate(self.manifest)

    def test_unrecognized_component_key_rejected(self):
        self.manifest["skills"] = ["./skills/annotate-image"]
        with self.assertRaises(ValidationError):
            self.validator.validate(self.manifest)

    def test_package_is_contained_and_skill_discoverable(self):
        skills = list((PLUGIN / "skills").glob("*/SKILL.md"))
        self.assertTrue(skills)
        for path in PLUGIN.rglob("*"):
            self.assertTrue(path.resolve().is_relative_to(PLUGIN.resolve()), str(path))
        for path in skills:
            content = path.read_text()
            self.assertTrue(content.startswith("---\n"))
            header = yaml.safe_load(content.split("---", 2)[1])
            self.assertEqual(header["name"], path.parent.name)
            self.assertRegex(header["name"], r"^[a-z0-9]+(?:-[a-z0-9]+)*$")
            self.assertLessEqual(len(header["name"]), 64)
            self.assertIsInstance(header["description"], str)
            self.assertTrue(header["description"].strip())
            self.assertLessEqual(len(header["description"]), 1024)


if __name__ == "__main__":
    unittest.main()
