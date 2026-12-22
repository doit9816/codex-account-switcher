const assert = require("assert");
const fs = require("fs");
const path = require("path");

const demoPath = path.join(__dirname, "..", "public", "deeplink-demo.html");
const html = fs.readFileSync(demoPath, "utf8");

assert.match(html, /codexswitcher:\/\/v1\/import/);
assert.match(html, /id="openNative"/);
assert.match(html, /导入到 CodexSwitcher/);
assert.doesNotMatch(html, /ccswitch/i);
assert.doesNotMatch(html, /CC Switch/);
assert.doesNotMatch(html, /openCcSwitch/);

const builder = html.match(/function buildLink\(\) \{[\s\S]*?\n    \}/);
assert.ok(builder, "demo should keep a buildLink helper");
assert.match(builder[0], /codexswitcher:\/\/v1\/import/);
assert.doesNotMatch(builder[0], /ccswitch/i);

console.log("deeplink demo checks passed");
