# ScribbleCap agent plugin

A skills-only package targeting [Agent Plugins 1.0.0](https://github.com/agentplugins/agent-plugins-spec/blob/main/spec/1.0.0.md).
It contains no MCP server, hooks, executable scripts or automatic installer.

Point a client that supports this specification at this `agent-plugin/` directory,
using that client's documented local-plugin installation mechanism. The root is
`plugin.json`; skills are discovered under `skills/`. Client support and permission
prompts vary: this format alone does not guarantee installation in any named client.
For a skills-only host, install `skills/annotate-image/` using its skill mechanism.
Restart or reload the host if required, then ask it to annotate an image with the
ScribbleCap skill. No live host installation has been smoke-tested yet.

Install the `scribblecap` CLI separately; see [CLI documentation](../docs/cli.md).
The entire plugin directory is portable, including examples and licence files.
Image workflows only; this package does not automate PDF pages or desktop capture.

Example request: “Use ScribbleCap to put a red rectangle around the login form,
label it ‘Review’, and give me an editable PNG and a flattened PNG for sharing.
Keep the original unchanged.” The agent must inspect the image and adapt coordinates.

Editable files contain the original image. This is not a secure-redaction tool.

Validation from the repository root:

```sh
python3 -m venv /tmp/scribblecap-plugin-validation
/tmp/scribblecap-plugin-validation/bin/pip install -r tests/agent-plugin/requirements.txt
/tmp/scribblecap-plugin-validation/bin/python tests/agent-plugin/validate.py
cargo test -p scribblecap-cli --locked
```

The package is MIT OR Apache-2.0, matching ScribbleCap. The test-only upstream
manifest schema is Apache-2.0; see `tests/agent-plugin/README.md` in the repository.
