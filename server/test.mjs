// Run with: node server/test.mjs
import assert from "node:assert/strict";
import worker from "./src/index.js";

let sent = null;
let answer = () => Response.json({ access_token: "a", refresh_token: "r", id_token: "private", expires_in: 3599 });
globalThis.fetch = async (url, init) => { sent = { url, body: new URLSearchParams(init.body) }; return answer(); };
const env = { GOOGLE_CLIENT_ID: "id", GOOGLE_CLIENT_SECRET: "hush" };
const call = (body, { path = "/token", method = "POST", e = env } = {}) => {
  sent = null;
  return worker.fetch(new Request("https://x.test" + path, { method, body: method === "POST" ? new URLSearchParams(body) : undefined }), e);
};
const code = { grant_type: "authorization_code", code: "c", code_verifier: "v".repeat(43), redirect_uri: "http://127.0.0.1:5000" };

let r = await call({ ...code, client_id: "other", client_secret: "other", extra: "1" });
let j = await r.json();
assert.equal(r.status, 200);
assert.equal(j.access_token, "a");
assert.equal(j.id_token, undefined);
assert.equal(r.headers.get("Cache-Control"), "no-store");
assert.equal(sent.url, "https://oauth2.googleapis.com/token");
assert.equal(sent.body.get("client_id"), "id");
assert.equal(sent.body.get("client_secret"), "hush");
assert.equal(sent.body.get("extra"), null);

r = await call({ grant_type: "refresh_token", refresh_token: "r" });
assert.equal(r.status, 200);
assert.equal(sent.body.get("refresh_token"), "r");

for (const bad of [
  {}, { ...code, redirect_uri: "https://evil.test" }, { ...code, redirect_uri: "http://127.0.0.1:5000@evil.test" },
  { ...code, code_verifier: "short" }, { ...code, code: "" }, { grant_type: "client_credentials" }, { grant_type: "refresh_token" },
]) {
  assert.equal((await call(bad)).status, 400);
  assert.equal(sent, null);
}
assert.equal((await call(code, { path: "/" })).status, 404);
assert.equal((await call(code, { method: "GET" })).status, 405);
assert.equal((await call({ ...code, code: "x".repeat(9000) })).status, 413);
assert.equal((await call(code, { e: {} })).status, 503);
assert.equal((await call(code, { e: { ...env, LIMIT: { limit: async () => ({ success: false }) } } })).status, 429);

answer = () => Response.json({ error: "invalid_grant", error_description: "hush" }, { status: 400 });
r = await call(code);
const text = await r.text();
assert.equal(r.status, 400);
assert.ok(text.includes("invalid_grant") && !text.includes("hush"));
answer = () => { throw new Error("offline"); };
assert.equal((await call(code)).status, 502);
console.log("server OK");
