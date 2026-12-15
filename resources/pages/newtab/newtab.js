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
