import { sha256 } from "lib/sha256";

export function gravatarUrl(email: string, size: number): string {
  return gravatarUrlFromHash(sha256(email.trim().toLowerCase()), size);
}

export function gravatarUrlFromHash(hash: string, size: number): string {
  return `https://gravatar.com/avatar/${hash}?d=404&s=${size}`;
}
