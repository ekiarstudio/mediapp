// Escaping for GitHub workflow commands such as ::error, shared by the
// project's checks so that text from a file or a commit cannot change how an
// annotation is read.

export function escapeData(text) {
  return String(text).replace(/%/g, '%25').replace(/\r/g, '%0D').replace(/\n/g, '%0A');
}

export function escapeProperty(text) {
  return escapeData(text).replace(/:/g, '%3A').replace(/,/g, '%2C');
}
