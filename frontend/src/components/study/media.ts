/** URL of a collection media file, authorised by the signed token from /api/review/*. */
export function mediaUrl(file: string, token: string): string {
  return `${window.location.origin}/api/media-file/${encodeURIComponent(file)}?t=${encodeURIComponent(token)}`;
}

/** What goes before and after a file's (encoded) name in its URL. */
export function mediaUrlParts(token: string): [string, string] {
  return [`${window.location.origin}/api/media-file/`, `?t=${encodeURIComponent(token)}`];
}
