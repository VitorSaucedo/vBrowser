// Settings page: shows the current settings and saves each change at once.
// Talks to the browser through vbrowser://settings/api/, which answers only
// this page (see vb-engine's api module).

const API = "vbrowser://settings/api/";
const form = document.getElementById("settings");
const status = document.getElementById("status");

/** Calls the API and returns the settings it answers with. */
async function call(endpoint, method) {
  const response = await fetch(API + endpoint, { method, cache: "no-store" });
  if (!response.ok) {
    throw new Error(String(response.status));
  }
  return response.json();
}

/** Shows `settings` (key to text value) in the form. */
function show(settings) {
  for (const name of ["language", "search", "appearance", "startup"]) {
    for (const radio of form.querySelectorAll(`input[name="${name}"]`)) {
      radio.checked = radio.value === settings[name];
    }
  }
  for (const name of [
    "blocking",
    "history",
    "filter_updates",
    "suggestions",
    "tracking_params",
    "force_dark",
  ]) {
    form.elements.namedItem(name).checked = settings[name] === "on";
  }
  form.elements.namedItem("suspend_after_minutes").value = settings.suspend_after_minutes;
  form.elements.namedItem("max_live_tabs").value = settings.max_live_tabs;
}

function report(key) {
  status.textContent = form.dataset[key] ?? "";
}

/** The text value the API expects for a form control. */
function valueOf(input) {
  if (input.type === "checkbox") {
    return input.checked ? "on" : "off";
  }
  return input.value.trim();
}

let current = null;

form.addEventListener("change", async (event) => {
  const input = event.target;
  if (!input.name) {
    return;
  }
  const query = new URLSearchParams({ [input.name]: valueOf(input) });
  try {
    current = await call(`set?${query}`, "POST");
    show(current);
    report("saved");
    if (input.name === "language") {
      // The browser fills the texts in: ask for the page in the new language.
      location.reload();
    }
  } catch (error) {
    if (current) {
      show(current);
    }
    report(error.message === "400" ? "invalid" : "saveFailed");
  }
});

// Sites where the user turned blocking off (from the shield in the address
// bar); each can be turned back on here.
const sites = document.getElementById("site-exceptions");

/** Lists `answer.sites`, or says there are none. */
function showSites(answer) {
  const items = answer.sites.map((site) => {
    const item = document.createElement("li");
    const name = document.createElement("span");
    name.textContent = site;
    const button = document.createElement("button");
    button.type = "button";
    button.textContent = sites.dataset.remove;
    button.addEventListener("click", async () => {
      try {
        const query = new URLSearchParams({ site });
        showSites(await call(`remove_site_exception?${query}`, "POST"));
        report("saved");
      } catch {
        report("saveFailed");
      }
    });
    item.append(name, button);
    return item;
  });
  if (items.length === 0) {
    const empty = document.createElement("li");
    empty.className = "empty";
    empty.textContent = sites.dataset.empty;
    items.push(empty);
  }
  sites.replaceChildren(...items);
}

// Filter lists: the version of each in use, when it was last checked, and
// a button to check now. While a check runs, the state is asked again every
// second until it ends.
const lists = document.getElementById("filter-lists");
const source = document.getElementById("filter-source");
const updateButton = document.getElementById("update-filters");
const CHECK_INTERVAL_MS = 1000;

function pad(number) {
  return String(number).padStart(2, "0");
}

/** `2026-12-16 18:02` in local time, the date in the language's format. */
function formatTime(milliseconds) {
  const date = new Date(milliseconds);
  const day = lists.dataset.dateFormat
    .replace("YYYY", date.getFullYear())
    .replace("MM", pad(date.getMonth() + 1))
    .replace("DD", pad(date.getDate()));
  return `${day} ${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

/** One line of details about a list. */
function listDetails(list) {
  const text = lists.dataset;
  const parts = [`${text.version} ${list.version}`];
  parts.push(list.checked === null ? text.never : `${text.checked} ${formatTime(list.checked)}`);
  const last = { updated: text.updated, unchanged: text.unchanged, failed: text.failed }[list.last];
  if (last) {
    parts.push(last);
  }
  return parts.join(" · ");
}

/** Shows the answer of the `filter_lists` API. */
function showFilters(answer) {
  lists.replaceChildren(...answer.lists.map((list) => {
    const item = document.createElement("li");
    const name = document.createElement("span");
    name.textContent = list.title;
    const details = document.createElement("span");
    details.className = "details";
    details.textContent = listDetails(list);
    item.append(name, details);
    return item;
  }));
  const unavailable = answer.state === "unavailable";
  source.textContent = unavailable ? source.dataset.unavailable : source.dataset[answer.source];
  const checking = answer.state === "checking";
  updateButton.hidden = unavailable;
  updateButton.disabled = checking;
  updateButton.textContent = checking ? updateButton.dataset.checking : updateButton.dataset.idle;
  if (checking) {
    setTimeout(refreshFilters, CHECK_INTERVAL_MS);
  }
}

async function refreshFilters() {
  try {
    showFilters(await call("filter_lists", "GET"));
  } catch {
    report("loadFailed");
  }
}

updateButton.addEventListener("click", async () => {
  try {
    showFilters(await call("update_filters", "POST"));
  } catch {
    report("saveFailed");
  }
});

// Enter in a number field would submit the form and reload the page.
form.addEventListener("submit", (event) => event.preventDefault());

try {
  current = await call("settings", "GET");
  show(current);
  showSites(await call("site_exceptions", "GET"));
  showFilters(await call("filter_lists", "GET"));
} catch {
  report("loadFailed");
}
