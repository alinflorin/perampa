/** Literal replaced by the Rust server with the real base URL when it serves the prerendered HTML. */
export const BASE_URL_PLACEHOLDER = '%%BASE_URL%%'

export function getBaseUrl(): string {
  if (typeof window !== 'undefined' && window.location?.origin) return window.location.origin
  return BASE_URL_PLACEHOLDER
}
