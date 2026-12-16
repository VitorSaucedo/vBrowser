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
  for (const radio of form.querySelectorAll('input[name="search"]')) {
    radio.checked = radio.value === settings.search;
  }
  for (const name of ["blocking", "history"]) {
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

// Enter in a number field would submit the form and reload the page.
form.addEventListener("submit", (event) => event.preventDefault());

try {
  current = await call("settings", "GET");
  show(current);
  showSites(await call("site_exceptions", "GET"));
} catch {
  report("loadFailed");
}
