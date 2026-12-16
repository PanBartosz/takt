// Native messaging only. No listeners for messages from pages or other extensions.
let port;
function connect() {
  if (port) return;
  const session = chrome.runtime.connectNative("org.takt.desktop");
  port = session;
  session.onDisconnect.addListener(() => {
    const error = chrome.runtime.lastError;
    if (session === port) port = null;
    if (error) console.warn("Takt native host unavailable");
  });
  session.onMessage.addListener(async ({ serial, q }) => {
    let data = null;
    try {
      const tabs = (await chrome.tabs.query({ active: true })).filter((t) => !t.incognito && !t.discarded);
      const candidates = q.op === "scan" ? tabs : tabs.filter((t) => t.id === q.tab);
      const replies = await Promise.all(
        candidates.map(async (t) => {
          try {
            const result = await chrome.tabs.sendMessage(t.id, q, { frameId: 0 });
            return result && { ...result, tab: t.id };
          } catch {
            return null;
          }
        }),
      );
      const matches = replies.filter(Boolean);
      if (matches.length === 1) data = matches[0];
    } finally {
      if (port === session) session.postMessage({ serial, data });
    }
  });
}
chrome.runtime.onStartup.addListener(connect);
chrome.runtime.onInstalled.addListener(connect);
chrome.action.onClicked.addListener(connect);
connect();
