import React from "react";
import { Turnstile, type TurnstileInstance } from "@marsidev/react-turnstile";

const SITE_KEY = import.meta.env.DEV ? undefined : import.meta.env.VITE_TURNSTILE_SITE_KEY;

export default function useTurnstile() {
  const ref = React.useRef<TurnstileInstance>(null);

  const getToken = async () => {
    if (!SITE_KEY || !ref.current) return undefined;
    try {
      return await ref.current.getResponsePromise();
    } catch {
      throw new Error("Verification failed. Please refresh the page and try again.");
    } finally {
      ref.current.reset();
    }
  };

  const widget = SITE_KEY ? <Turnstile ref={ref} siteKey={SITE_KEY} options={{ size: "invisible" }} /> : null;

  return { widget, getToken };
}
