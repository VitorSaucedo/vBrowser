// New tab page: greets by time of day and ignores empty searches.

const greeting = document.getElementById("greeting");
const hour = new Date().getHours();
const period = hour >= 5 && hour < 12 ? "morning" : hour >= 12 && hour < 18 ? "afternoon" : "evening";
const text = greeting.getAttribute(`data-${period}`);
if (text) {
  greeting.textContent = text;
}

const form = document.querySelector(".search");
const query = document.getElementById("query");
form.addEventListener("submit", (event) => {
  if (query.value.trim() === "") {
    event.preventDefault();
  }
});

// Shortcuts to the newest bookmarks, from vbrowser://newtab/api/, which
// answers only this page. Names and addresses come from the web or the
// user: they only ever reach the page as text, and only http(s) addresses
// become links. Site icons are not shown: fetching them would reach the
// network from the new tab page.
const shortcuts = document.getElementById("shortcuts");

function shortcut(bookmark) {
  let url;
  try {
    url = new URL(bookmark.url);
  } catch {
    return null;
  }
  if (url.protocol !== "http:" && url.protocol !== "https:") {
    return null;
  }
  const link = document.createElement("a");
  link.className = "shortcut";
  link.href = url.href;
  link.title = bookmark.title;
  const initial = document.createElement("span");
  initial.className = "initial";
  initial.setAttribute("aria-hidden", "true");
  initial.textContent = url.hostname.replace(/^www\./, "").charAt(0).toUpperCase();
  const name = document.createElement("span");
  name.className = "name";
  name.textContent = bookmark.title || url.host;
  link.append(initial, name);
  return link;
}

fetch("vbrowser://newtab/api/bookmarks", { cache: "no-store" })
  .then((response) => (response.ok ? response.json() : { bookmarks: [] }))
  .then((answer) => {
    const links = answer.bookmarks.map(shortcut).filter(Boolean);
    shortcuts.replaceChildren(...links);
    shortcuts.hidden = links.length === 0;
  })
  .catch(() => {
    shortcuts.hidden = true;
  });
