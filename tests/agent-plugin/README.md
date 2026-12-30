# Plugin validation

`plugin.schema.json` is the unmodified Agent Plugins 1.0.0 manifest schema from
https://github.com/agentplugins/agent-plugins-spec/blob/3d00b03add3144cf21697ece5b233cb2af41d886/schemas/1.0.0/plugin.schema.json.
Copyright belongs to its upstream contributors. It is Apache-2.0; the accompanying
`Apache-2.0.txt` retains that licence. Validation is offline after dependencies are
installed. The test dependencies `jsonschema` and `PyYAML` are MIT licensed.

The validation script checks the manifest against that schema, including negative
cases for unsupported versions and unknown manifest fields, and rejects symlink
escapes. Actual annotation examples run in `crates/cli/tests/cli.rs` through the
built CLI; no host-specific plugin loader is simulated.
