// Reading a hook's payload from stdin. Both fail open: a hook that cannot read
// its input must do nothing, not block work it does not understand.

export async function readAll(stream) {
  let out = "";
  stream.setEncoding("utf8");
  try {
    for await (const chunk of stream) out += chunk;
  } catch {
    // EPIPE from a parent that closed early: use whatever was read.
  }
  return out;
}

export function parseStdin(raw) {
  try {
    return JSON.parse(raw || "{}");
  } catch {
    return null;
  }
}
