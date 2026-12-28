// Google sign-in helper for Madify. It adds the client secret to the two token requests Madify needs, so the
// secret never ships inside the app. Nothing is stored or logged here.
const GOOGLE = "https://oauth2.googleapis.com/token";
const MAX_BODY = 8192;

const reply = (status, body) =>
  new Response(JSON.stringify(body), {
    status,
    headers: { "Content-Type": "application/json", "Cache-Control": "no-store", "X-Content-Type-Options": "nosniff" },
  });

/** Pick only the fields Madify may send. Returns null when the request is not one of the two allowed kinds. */
export function allowed(form) {
  const get = (k) => form.get(k) || "";
  if (get("grant_type") === "authorization_code") {
    // Loopback only: a code issued for any other address is never exchanged.
    const back = get("redirect_uri");
    if (!get("code") || !/^http:\/\/127\.0\.0\.1:\d{1,5}$/.test(back)) return null;
    if (!/^[A-Za-z0-9._~-]{43,128}$/.test(get("code_verifier"))) return null;
    return { grant_type: "authorization_code", code: get("code"), code_verifier: get("code_verifier"), redirect_uri: back };
  }
  if (get("grant_type") === "refresh_token" && get("refresh_token")) {
    return { grant_type: "refresh_token", refresh_token: get("refresh_token") };
  }
  return null;
}

export default {
  async fetch(request, env) {
    if (new URL(request.url).pathname !== "/token") return reply(404, { error: "not_found" });
    if (request.method !== "POST") return reply(405, { error: "method_not_allowed" });
    const ip = request.headers.get("CF-Connecting-IP") || "unknown";
    if (env.LIMIT && !(await env.LIMIT.limit({ key: ip })).success) return reply(429, { error: "slow_down" });
    if (Number(request.headers.get("Content-Length") || 0) > MAX_BODY) return reply(413, { error: "too_large" });
    const text = await request.text();
    if (text.length > MAX_BODY) return reply(413, { error: "too_large" });
    const fields = allowed(new URLSearchParams(text));
    if (!fields) return reply(400, { error: "invalid_request" });
    if (!env.GOOGLE_CLIENT_ID || !env.GOOGLE_CLIENT_SECRET) return reply(503, { error: "not_configured" });
    let answer, data;
    try {
      answer = await fetch(env.TOKEN_URL || GOOGLE, {
        method: "POST",
        body: new URLSearchParams({ ...fields, client_id: env.GOOGLE_CLIENT_ID, client_secret: env.GOOGLE_CLIENT_SECRET }),
      });
      data = await answer.json();
    } catch {
      return reply(502, { error: "google_unreachable" });
    }
    if (!answer.ok) return reply(answer.status, { error: String(data.error || "google_error") });
    const { access_token, refresh_token, expires_in, token_type, scope } = data;
    return reply(200, { access_token, refresh_token, expires_in, token_type, scope });
  },
};
