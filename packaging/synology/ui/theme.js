// Chooses light or dark before the first paint, so that nothing flashes.
(function () {
  var chosen = "auto";
  try { chosen = localStorage.getItem("nasdepot.theme") || "auto"; } catch (e) { /* private mode */ }
  // A link may ask for a mode, for this visit only.
  var asked = new URLSearchParams(location.search).get("theme");
  if (asked === "light" || asked === "dark") { chosen = asked; }
  var dark = chosen === "dark" ||
    (chosen === "auto" && window.matchMedia && window.matchMedia("(prefers-color-scheme: dark)").matches);
  document.documentElement.setAttribute("data-theme", dark ? "dark" : "light");
  document.documentElement.setAttribute("data-theme-choice", chosen);
})();
