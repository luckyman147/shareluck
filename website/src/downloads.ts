/** The version on the download buttons. */
export const VERSION = "0.4.1";
/** Set to true when the file is in the public release. Until then the button says "coming soon". */
export const READY = { windows: true, full: true, ubuntu: false };
/** `windows` is the small setup file. `full` brings its own web engine, for computers without Microsoft Edge WebView2. */
export const FILES = {
  windows: `Team-Day-${VERSION}-windows-small.exe`,
  full: `Team-Day-${VERSION}-windows.exe`,
  ubuntu: `Team-Day-${VERSION}-ubuntu.deb`,
};
