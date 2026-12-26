// Bookmarks page: lists, searches, renames and deletes bookmarks.
// Talks to the browser through vbrowser://bookmarks/api/, which answers only
// this page. Addresses and names come from the web or the user: they only
// ever reach the page as text (textContent), and only http(s) addresses
// become links.

const API = "vbrowser://bookmarks/api/";
const main = document.getElementById("bookmarks");
const texts = main.dataset;
const list = document.getElementById("list");
const search = document.getElementById("search");
const status = document.getElementById("status");
const transferActions = document.getElementById("transfer-actions");
const importButton = document.getElementById("import-bookmarks");
const exportButton = document.getElementById("export-bookmarks");
const TRANSFER_POLL_MS = 400;

/** Calls the API with `params` in the query; returns the JSON answer. */
async function call(endpoint, method, params = {}) {
  const query = new URLSearchParams(params).toString();
  const address = API + endpoint + (query ? `?${query}` : "");
  const response = await fetch(address, { method, cache: "no-store" });
  if (!response.ok) {
    throw new Error(String(response.status));
  }
  return response.json();
}

/** The address as a link target if it is a web address, else null. */
function webAddress(text) {
  try {
    const url = new URL(text);
    return url.protocol === "http:" || url.protocol === "https:" ? url : null;
  } catch {
    return null;
  }
}

function say(key) {
  status.textContent = key ? texts[key] ?? "" : "";
}

function sayText(message) {
  status.textContent = message;
}

function sayIfEmpty() {
  if (!list.firstElementChild) {
    say(search.value.trim() ? "noResults" : "empty");
  }
}

function button(label, className, onClick) {
  const element = document.createElement("button");
  element.type = "button";
  element.className = className;
  element.textContent = label;
  element.addEventListener("click", onClick);
  return element;
}

function remove(item, bookmark) {
  call("delete", "POST", { id: bookmark.id })
    .then(() => {
      item.remove();
      sayIfEmpty();
    })
    .catch(() => say("actionFailed"));
}

/** Swaps the item's contents for a form that renames the bookmark. */
function rename(item, bookmark) {
  const form = document.createElement("form");
  form.className = "rename";
  const input = document.createElement("input");
  input.type = "text";
  input.value = bookmark.title;
  input.setAttribute("aria-label", texts.name);
  const save = document.createElement("button");
  save.type = "submit";
  save.className = "primary";
  save.textContent = texts.save;
  const cancel = button(texts.cancel, "quiet", () => item.replaceWith(entry(bookmark)));
  form.append(input, save, cancel);
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    const title = input.value.trim();
    if (!title) {
      input.focus();
      return;
    }
    call("rename", "POST", { id: bookmark.id, title })
      .then(() => {
        const renamed = entry({ ...bookmark, title });
        item.replaceWith(renamed);
        renamed.querySelector(".rename-button")?.focus();
      })
      .catch(() => say("actionFailed"));
  });
  input.addEventListener("keydown", (event) => {
    if (event.key === "Escape") {
      item.replaceWith(entry(bookmark));
    }
  });
  item.replaceChildren(form);
  input.focus();
  input.select();
}

/** One bookmark as a list item. */
function entry(bookmark) {
  const item = document.createElement("li");
  item.className = "bookmark";

  const url = webAddress(bookmark.url);
  const initial = document.createElement("span");
  initial.className = "initial";
  initial.setAttribute("aria-hidden", "true");
  initial.textContent = (url ? url.hostname.replace(/^www\./, "") : bookmark.title)
    .charAt(0)
    .toUpperCase();

  const page = document.createElement("div");
  page.className = "page";
  const name = document.createElement(url ? "a" : "span");
  name.textContent = bookmark.title || bookmark.url;
  if (url) {
    name.href = url.href;
  }
  const host = document.createElement("span");
  host.className = "host";
  host.textContent = url ? url.host : bookmark.url;
  page.append(name, host);

  const renameButton = button(texts.rename, "quiet small rename-button", () =>
    rename(item, bookmark),
  );
  const removeButton = button("×", "remove", () => remove(item, bookmark));
  removeButton.setAttribute("aria-label", texts.delete);
  removeButton.title = texts.delete;

  item.append(initial, page, renameButton, removeButton);
  return item;
}

// Each listing gets a number, so answers to older ones are dropped.
let generation = 0;

async function load() {
  const current = ++generation;
  const text = search.value.trim();
  try {
    const answer = await call("list", "GET", text ? { text } : {});
    if (current !== generation) {
      return;
    }
    list.replaceChildren(...answer.bookmarks.map(entry));
    say(null);
    sayIfEmpty();
  } catch {
    if (current === generation) {
      say("loadFailed");
    }
  }
}

let typing = null;
search.addEventListener("input", () => {
  clearTimeout(typing);
  typing = setTimeout(load, 250);
});
document.getElementById("search-form").addEventListener("submit", (event) => {
  event.preventDefault();
  clearTimeout(typing);
  load();
});

let transferTimer = null;
let waitingForTransfer = false;

function formatCount(count, oneKey, manyKey, noneKey) {
  if (count === 0 && noneKey) {
    return texts[noneKey] ?? "";
  }
  if (count === 1) {
    return texts[oneKey] ?? "";
  }
  return `${count} ${texts[manyKey] ?? ""}`;
}

function applyTransfer(answer) {
  transferActions.hidden = !answer.available;
  const busy = answer.state === "busy";
  importButton.disabled = busy;
  exportButton.disabled = busy;
  if (busy) {
    waitingForTransfer = true;
    clearTimeout(transferTimer);
    transferTimer = setTimeout(pollTransfer, TRANSFER_POLL_MS);
    return;
  }
  if (!waitingForTransfer || !answer.result) {
    return;
  }
  waitingForTransfer = false;
  const result = answer.result;
  if (result.kind === "imported") {
    const message = formatCount(
      result.count,
      "importedOne",
      "importedMany",
      "importedNone",
    );
    if (result.count > 0) {
      load().then(() => sayText(message));
    } else {
      sayText(message);
    }
  } else if (result.kind === "exported") {
    sayText(formatCount(result.count, "exportedOne", "exportedMany", null));
  } else if (result.kind === "failed") {
    say("actionFailed");
  }
}

async function pollTransfer() {
  try {
    applyTransfer(await call("transfer", "GET"));
  } catch {
    waitingForTransfer = false;
    importButton.disabled = false;
    exportButton.disabled = false;
    say("actionFailed");
  }
}

async function startTransfer(endpoint) {
  waitingForTransfer = true;
  importButton.disabled = true;
  exportButton.disabled = true;
  try {
    applyTransfer(await call(endpoint, "POST"));
  } catch {
    waitingForTransfer = false;
    importButton.disabled = false;
    exportButton.disabled = false;
    say("actionFailed");
  }
}

importButton.addEventListener("click", () => startTransfer("import"));
exportButton.addEventListener("click", () => startTransfer("export"));

load();
pollTransfer();
