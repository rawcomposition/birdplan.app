import { HTTPException } from "hono/http-exception";
import { IS_DEV } from "lib/config.js";

const VERIFY_URL = "https://challenges.cloudflare.com/turnstile/v0/siteverify";

export async function verifyTurnstile(token: string | undefined, ip: string) {
  if (IS_DEV) return;
  const secret = process.env.TURNSTILE_SECRET_KEY;

  const failed = new HTTPException(403, { message: "Verification failed. Please refresh the page and try again." });
  if (!token) throw failed;

  const res = await fetch(VERIFY_URL, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ secret, response: token, ...(ip !== "unknown" && { remoteip: ip }) }),
  });
  const data = (await res.json()) as { success: boolean };
  if (!data.success) throw failed;
}
