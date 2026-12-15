import { Hono } from "hono";
import { HTTPException } from "hono/http-exception";
import { sendEmail } from "lib/email.js";
import { verifyTurnstile } from "lib/turnstile.js";

const contact = new Hono();

const escapeHtml = (value: string) =>
  value
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");

type ContactRequest = {
  name: string;
  email: string;
  type: string;
  message: string;
  browserInfo: {
    userAgent: string;
    screenWidth: number;
    screenHeight: number;
    userId: string;
  };
  turnstileToken?: string;
};

const getIp = (c: { req: { header: (name: string) => string | undefined } }) =>
  c.req.header("x-forwarded-for")?.split(",")[0]?.trim() || "unknown";

contact.post("/", async (c) => {
  const data = await c.req.json<ContactRequest>();
  const { name, email, type, message, browserInfo, turnstileToken } = data;

  if (!name || !email || !type || !message) {
    throw new HTTPException(400, { message: "Missing required fields" });
  }

  await verifyTurnstile(turnstileToken, getIp(c));

  const isSpam =
    message.toUpperCase().includes("SEO") ||
    // Throwaway addresses with long dotted local parts (e.g. a.b.c.d.e@gmail.com)
    email.split(".").length > 5 ||
    // Random-string bot payloads: a long message with no whitespace at all
    (message.length > 20 && !/\s/.test(message.trim())) ||
    // Scripts spoofing legacy browsers that can't actually run the app
    /MSIE|Trident|Camino|AOL|BonEcho|Cheshire/.test(browserInfo?.userAgent ?? "");

  if (isSpam) {
    return c.json({ success: true });
  }

  const html = `
    <p><strong>From:</strong> ${escapeHtml(name)} (${escapeHtml(email)})</p>
    <p><strong>Type:</strong> ${escapeHtml(type)}</p>
    <p><strong>Message:</strong></p>
    <p>${escapeHtml(message).replace(/\n/g, "<br />")}</p>
    <hr />
    <p><strong>User ID:</strong> ${escapeHtml(String(browserInfo?.userId))}</p>
    <p><strong>Browser:</strong> ${escapeHtml(String(browserInfo?.userAgent))}</p>
    <p><strong>Screen Size:</strong> ${escapeHtml(`${browserInfo?.screenWidth}x${browserInfo?.screenHeight}`)}</p>
  `;

  await sendEmail({
    to: "support@birdplan.app",
    subject: `BirdPlan.app Message from ${name}`,
    html,
    replyTo: email,
  });

  return c.json({ success: true });
});

export default contact;
