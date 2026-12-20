// History page: lists visits by day, searches them and deletes them.
// Talks to the browser through vbrowser://history/api/, which answers only
// this page. Addresses and titles come from the web: they only ever reach
// the page as text (textContent), and only http(s) addresses become links.

const API = "vbrowser://history/api/";
const main = document.getElementById("history");
const texts = main.dataset;
const list = document.getElementById("list");
const search = document.getElementById("search");
const status = document.getElementById("status");
const more = document.getElementById("more");
const confirmBox = document.getElementById("confirm");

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

const pad = (number) => String(number).padStart(2, "0");

/** "Today", "Yesterday" or the date, in local time and the page's language. */
function dayLabel(date) {
  const day = new Date(date.getFullYear(), date.getMonth(), date.getDate());
  const now = new Date();
  const today = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  const days = Math.round((today - day) / 86400000);
  if (days === 0) {
    return texts.today;
  }
  if (days === 1) {
    return texts.yesterday;
  }
  return texts.dateFormat
    .replace("YYYY", date.getFullYear())
    .replace("MM", pad(date.getMonth() + 1))
    .replace("DD", pad(date.getDate()));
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

// Listing state: the next page starts before `cursor`; `group` is the list
// of the day shown last, `day` its label.
let cursor = null;
let day = null;
let group = null;
// Each new listing gets a number, so answers to older ones are dropped.
let generation = 0;

function say(key) {
  status.textContent = key ? texts[key] ?? "" : "";
}

function remove(item, visit) {
  call("delete", "POST", { id: visit.id })
    .then(() => {
      const dayList = item.parentElement;
      item.remove();
      if (dayList && dayList.children.length === 0) {
        dayList.previousElementSibling?.remove();
        dayList.remove();
      }
      if (!list.firstElementChild) {
        say(search.value.trim() ? "noResults" : "empty");
      }
    })
    .catch(() => say("actionFailed"));
}

function show(visit) {
  const date = new Date(visit.time);
  const label = dayLabel(date);
  if (label !== day || !group) {
    day = label;
    const heading = document.createElement("h2");
    heading.textContent = label;
    group = document.createElement("ul");
    group.className = "day";
    list.append(heading, group);
  }
  const item = document.createElement("li");
  item.className = "visit";

  const time = document.createElement("span");
  time.className = "time";
  time.textContent = `${pad(date.getHours())}:${pad(date.getMinutes())}`;

  const page = document.createElement("div");
  page.className = "page";
  const url = webAddress(visit.url);
  const name = document.createElement(url ? "a" : "span");
  name.textContent = visit.title || visit.url;
  if (url) {
    name.href = url.href;
  }
  const host = document.createElement("span");
  host.className = "host";
  host.textContent = url ? url.host : visit.url;
  page.append(name, host);

  const button = document.createElement("button");
  button.type = "button";
  button.className = "remove";
  button.textContent = "×";
  button.setAttribute("aria-label", texts.delete);
  button.title = texts.delete;
  button.addEventListener("click", () => remove(item, visit));

  item.append(time, page, button);
  group.append(item);
}

/** Lists the first page again (`fresh`) or the next one. */
async function load(fresh) {
  const current = fresh ? ++generation : generation;
  const params = {};
  const text = search.value.trim();
  if (text) {
    params.text = text;
  }
  if (!fresh && cursor) {
    params.before_time = cursor.time;
    params.before_id = cursor.id;
  }
  try {
    const answer = await call("visits", "GET", params);
    if (current !== generation) {
      return;
    }
    if (fresh) {
      list.replaceChildren();
      day = null;
      group = null;
    }
    answer.visits.forEach(show);
    const last = answer.visits.at(-1);
    if (last) {
      cursor = { time: last.time, id: last.id };
    }
    more.hidden = !answer.more;
    if (fresh && answer.visits.length === 0) {
      say(text ? "noResults" : "empty");
    } else {
      say(null);
    }
  } catch {
    if (current === generation) {
      say("loadFailed");
    }
  }
}

let typing = null;
search.addEventListener("input", () => {
  clearTimeout(typing);
  typing = setTimeout(() => load(true), 250);
});
document.getElementById("search-form").addEventListener("submit", (event) => {
  event.preventDefault();
  clearTimeout(typing);
  load(true);
});
more.addEventListener("click", () => load(false));

document.getElementById("clear").addEventListener("click", () => {
  confirmBox.hidden = false;
  document.getElementById("clear-no").focus();
});
document.getElementById("clear-no").addEventListener("click", () => {
  confirmBox.hidden = true;
});
document.getElementById("clear-yes").addEventListener("click", () => {
  confirmBox.hidden = true;
  call("clear", "POST")
    .then(() => load(true))
    .catch(() => say("actionFailed"));
});

load(true);
