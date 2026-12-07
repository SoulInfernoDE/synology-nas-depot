// Smart NAS Depot, the app in DSM. Plain JavaScript without libraries. Every text
// comes from the program's catalogs (`app-*` messages); nothing is written here.
(function () {
  "use strict";

  // --- Basics ----------------------------------------------------------------

  var parentSyno = (function () {
    try { return window.parent && window.parent.SYNO ? window.parent.SYNO : null; } catch (e) { return null; }
  })();
  var LANG = (function () {
    var asked = new URLSearchParams(location.search).get("lang");
    var dsm = parentSyno && parentSyno.SDS && parentSyno.SDS.Session && parentSyno.SDS.Session.lang;
    var code = asked || dsm || navigator.language || "en";
    return /^(ger|de)/i.test(code) ? "ger" : "enu";
  })();
  var TOKEN = (function () {
    try { return (parentSyno && parentSyno.SDS.Session.SynoToken) || ""; } catch (e) { return ""; }
  })();

  var S = { view: "start", data: null, texts: {}, feedsInDsm: null, busy: false };
  // A link may open a page directly, for example #packages.
  var VIEW_NAMES = ["start", "packages", "share", "reach", "tokens", "log"];
  if (VIEW_NAMES.indexOf(location.hash.slice(1)) >= 0) { S.view = location.hash.slice(1); }

  function T(key, vars) {
    var text = S.texts["app-" + key];
    if (text === undefined) { return key; }
    return text.replace(/\{([a-z0-9-]+)\}/g, function (all, name) {
      return vars && vars[name] !== undefined ? String(vars[name]) : all;
    });
  }

  // Builds elements; text is always inserted as text, never as HTML.
  function el(tag, attrs, children) {
    var node = document.createElement(tag);
    Object.keys(attrs || {}).forEach(function (name) {
      var value = attrs[name];
      if (value === null || value === undefined || value === false) { return; }
      if (name === "class") { node.className = value; }
      else if (name === "text") { node.textContent = value; }
      else if (name.slice(0, 2) === "on") { node.addEventListener(name.slice(2), value); }
      else { node.setAttribute(name, value === true ? "" : value); }
    });
    (children || []).forEach(function (child) {
      if (child === null || child === undefined || child === false) { return; }
      node.appendChild(typeof child === "string" ? document.createTextNode(child) : child);
    });
    return node;
  }

  var SVG = "http://www.w3.org/2000/svg";
  function svg(markup, cls) {
    var wrap = document.createElementNS(SVG, "svg");
    wrap.setAttribute("viewBox", "0 0 24 24");
    wrap.setAttribute("aria-hidden", "true");
    wrap.setAttribute("fill", "none");
    wrap.setAttribute("stroke", "currentColor");
    wrap.setAttribute("stroke-width", "1.8");
    wrap.setAttribute("stroke-linecap", "round");
    wrap.setAttribute("stroke-linejoin", "round");
    if (cls) { wrap.setAttribute("class", cls); }
    // The markup is fixed in this file; nothing from outside goes in.
    wrap.innerHTML = markup;
    return wrap;
  }

  var ICON = {
    start: '<path d="M4 11.5 12 5l8 6.5V19a1 1 0 0 1-1 1h-4.5v-5h-5v5H5a1 1 0 0 1-1-1z"/>',
    packages: '<path d="m12 3 8 4v10l-8 4-8-4V7z"/><path d="m4 7 8 4 8-4M12 11v10"/>',
    share: '<circle cx="8" cy="9" r="3"/><circle cx="17" cy="8" r="2.5"/><path d="M3 19c.6-3 2.6-4.6 5-4.6s4.4 1.6 5 4.6M14 14.2c.9-.6 1.9-.9 3-.9 2.1 0 3.6 1.4 4 3.7"/>',
    reach: '<circle cx="12" cy="12" r="8.5"/><path d="M3.5 12h17M12 3.5c2.6 2.4 3.8 5.2 3.8 8.5s-1.2 6.1-3.8 8.5c-2.6-2.4-3.8-5.2-3.8-8.5S9.4 5.9 12 3.5z"/>',
    tokens: '<circle cx="8" cy="15" r="4"/><path d="m11 12 8-8M16 7l2 2M14 9l2 2"/>',
    log: '<path d="M5 5h14M5 10h14M5 15h9M5 20h6"/>',
    sun: '<circle cx="12" cy="12" r="4"/><path d="M12 2.5v2M12 19.5v2M4.6 4.6 6 6M18 18l1.4 1.4M2.5 12h2M19.5 12h2M4.6 19.4 6 18M18 6l1.4-1.4"/>',
    moon: '<path d="M19.5 14.5A8 8 0 0 1 9.5 4.5a8 8 0 1 0 10 10z"/>',
    auto: '<circle cx="12" cy="12" r="8.5"/><path d="M12 3.5v17a8.5 8.5 0 0 0 0-17z" fill="currentColor"/>',
    copy: '<rect x="8" y="8" width="12" height="12" rx="2.5"/><path d="M16 8V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h2"/>',
    plus: '<path d="M12 5v14M5 12h14"/>',
    check: '<path d="m5 12.5 4.5 4.5L19 7"/>',
    info: '<circle cx="12" cy="12" r="9"/><path d="M12 11v5.5M12 7.6v.1"/>',
    nas: '<rect x="5" y="3.5" width="14" height="17" rx="2.5"/><path d="M8.5 8h7M8.5 11.5h7"/><circle cx="12" cy="16.5" r="1.2"/>',
    home: '<path d="M3.5 11 12 4l8.5 7"/><path d="M6 9.5V20h12V9.5"/><path d="M9.5 15.5a3.5 3.5 0 0 1 5 0M11 17.8a1.4 1.4 0 0 1 2 0"/>',
    globe: '<circle cx="12" cy="12" r="8.5"/><path d="M3.5 12h17M12 3.5c2.6 2.4 3.8 5.2 3.8 8.5s-1.2 6.1-3.8 8.5c-2.6-2.4-3.8-5.2-3.8-8.5S9.4 5.9 12 3.5z"/>'
  };

  // A box with feed waves: the empty states.
  var ILLUSTRATION = '<g stroke="none"><path d="M12 13 20 15.6 12 18.2 4 15.6z" fill="#6b4416" opacity=".9"/>' +
    '<path d="M4 15.6 12 18.2V23L4 20.4z" fill="#f2b25c"/><path d="M20 15.6 12 18.2V23l8-2.6z" fill="#d98c34"/>' +
    '<path d="M4 15.6 12 18.2 9.8 20.4 1.8 17.8z" fill="#ffd796"/><path d="M20 15.6 12 18.2l2.2 2.2 8-2.6z" fill="#eaa643"/></g>' +
    '<path d="M9.2 9.6a4 4 0 0 1 5.6 0M7 7.4a7.1 7.1 0 0 1 10 0" stroke="#2fa67a" stroke-width="1.6"/>';

  // --- Talking to the program and to DSM -----------------------------------------

  function api(action, body, extra) {
    var query = "action=" + encodeURIComponent(action) + "&lang=" + LANG + (extra || "");
    var raw = body instanceof Blob || body instanceof ArrayBuffer;
    var controller = new AbortController();
    var timer = setTimeout(function () { controller.abort(); }, 120000);
    return fetch("api.cgi?" + query, {
      method: "POST",
      credentials: "same-origin",
      cache: "no-store",
      signal: controller.signal,
      headers: {
        "X-NasDepot": "1",
        "X-SYNO-TOKEN": TOKEN,
        "Content-Type": raw ? "application/octet-stream" : "application/json"
      },
      body: raw ? body : JSON.stringify(body || {})
    }).then(function (response) {
      return response.json().catch(function () { return { ok: false, error: "not-json" }; });
    }, function () {
      return { ok: false, error: "unreachable" };
    }).then(function (answer) {
      clearTimeout(timer);
      if (!answer.ok) {
        var error = new Error(answer.detail || T("error-" + answer.error) || answer.error);
        error.code = answer.error;
        throw error;
      }
      return answer;
    });
  }

  // DSM's own interface, as the signed-in user.
  function dsm(api, method, version, params) {
    var form = new URLSearchParams();
    form.set("api", api);
    form.set("method", method);
    form.set("version", String(version));
    Object.keys(params || {}).forEach(function (name) { form.set(name, JSON.stringify(params[name])); });
    return fetch("/webapi/entry.cgi", {
      method: "POST",
      credentials: "same-origin",
      headers: { "X-SYNO-TOKEN": TOKEN, "Content-Type": "application/x-www-form-urlencoded" },
      body: form.toString()
    }).then(function (response) { return response.json(); }).then(function (answer) {
      if (!answer.success) {
        var error = new Error(T("dsm-failed", { code: answer.error && answer.error.code }));
        error.code = answer.error && answer.error.code;
        throw error;
      }
      return answer.data || {};
    });
  }

  var inDsm = !!(parentSyno && TOKEN);

  // --- Small helpers ---------------------------------------------------------------

  function toast(text, bad) {
    var box = document.getElementById("toasts");
    var item = el("div", { class: "toast" + (bad ? " bad" : "") }, [
      svg(bad ? ICON.info : ICON.check), el("span", { text: text })
    ]);
    box.appendChild(item);
    setTimeout(function () { item.remove(); }, bad ? 7000 : 3500);
  }

  function fail(error) { toast(error.message || String(error), true); }

  function bytes(size) {
    var units = ["B", "KB", "MB", "GB"];
    var value = Number(size) || 0;
    var unit = 0;
    while (value >= 1024 && unit < units.length - 1) { value /= 1024; unit += 1; }
    return (unit ? value.toFixed(value < 10 ? 1 : 0) : value) + " " + units[unit];
  }

  function date(seconds) {
    if (!seconds) { return ""; }
    return new Date(seconds * 1000).toLocaleDateString(LANG === "ger" ? "de-DE" : "en-GB", {
      day: "numeric", month: "short", year: "numeric"
    });
  }

  function copy(text) {
    var done = function () { toast(T("copied")); };
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(text).then(done, function () { fallbackCopy(text); done(); });
    } else { fallbackCopy(text); done(); }
  }
  function fallbackCopy(text) {
    var area = el("textarea", { style: "position:fixed;opacity:0" });
    area.value = text;
    document.body.appendChild(area);
    area.select();
    try { document.execCommand("copy"); } catch (e) { /* nothing more to try */ }
    area.remove();
  }

  function initial(name) { return (name || "?").replace(/[^A-Za-z0-9]/g, "").slice(0, 1).toUpperCase() || "?"; }

  // The address other devices use, after the setting "who may get packages".
  function sharedBase() {
    var settings = S.data.settings;
    if (settings.reach === "local") { return ""; }
    return (settings.public_url || "").replace(/\/$/, "");
  }

  function localFeed() { return "http://127.0.0.1:" + S.data.port + "/"; }

  // --- Dialog ------------------------------------------------------------------------

  var lastFocus = null;
  function dialog(title, lead, body, actions) {
    var veil = document.getElementById("veil");
    var box = document.getElementById("dialog");
    box.textContent = "";
    box.appendChild(el("h2", { id: "dialog-title", text: title }));
    if (lead) { box.appendChild(el("p", { class: "lead", text: lead })); }
    if (body) { box.appendChild(body); }
    var row = el("div", { class: "actions" });
    actions.forEach(function (action) {
      row.appendChild(el("button", {
        type: "button",
        class: "button" + (action.kind ? " " + action.kind : ""),
        text: action.label,
        onclick: function () {
          var result = action.run ? action.run() : null;
          if (result && result.then) {
            result.then(closeDialog, fail);
          } else if (result !== false) { closeDialog(); }
        }
      }));
    });
    box.appendChild(row);
    lastFocus = document.activeElement;
    veil.hidden = false;
    var first = box.querySelector("input, select, .button:last-child");
    if (first) { first.focus(); }
  }
  function closeDialog() {
    document.getElementById("veil").hidden = true;
    if (lastFocus && lastFocus.focus) { lastFocus.focus(); }
  }
  document.addEventListener("keydown", function (event) {
    if (event.key === "Escape" && !document.getElementById("veil").hidden) { closeDialog(); }
  });

  function confirmThen(title, lead, label, kind, run) {
    dialog(title, lead, null, [
      { label: T("cancel"), kind: "quiet" },
      { label: label, kind: kind, run: run }
    ]);
  }

  // --- Navigation --------------------------------------------------------------------

  var VIEWS = [
    { id: "start", icon: "start", label: "nav-start" },
    { id: "packages", icon: "packages", label: "nav-packages", count: function () { return S.data.waiting.length; } },
    { id: "share", icon: "share", label: "nav-share" },
    { id: "reach", icon: "reach", label: "nav-reach" },
    { group: "nav-developers" },
    { id: "tokens", icon: "tokens", label: "nav-tokens" },
    { id: "log", icon: "log", label: "nav-log" }
  ];

  function renderNav() {
    var nav = document.getElementById("nav");
    nav.textContent = "";
    var buttons = [];
    VIEWS.forEach(function (view) {
      if (view.group) { nav.appendChild(el("div", { class: "nav-label", text: T(view.group) })); return; }
      var count = view.count ? view.count() : 0;
      var button = el("button", {
        type: "button",
        "aria-current": S.view === view.id ? "page" : null,
        title: T(view.label),
        onclick: function () { go(view.id); }
      }, [
        svg(ICON[view.icon]),
        el("span", { class: "label", text: T(view.label) }),
        count ? el("span", { class: "count", text: String(count), "aria-label": T("waiting-count", { count: count }) }) : null
      ]);
      buttons.push(button);
      nav.appendChild(button);
    });
    // Arrow keys move between the entries.
    nav.onkeydown = function (event) {
      var index = buttons.indexOf(document.activeElement);
      if (index < 0) { return; }
      var next = event.key === "ArrowDown" ? index + 1 : event.key === "ArrowUp" ? index - 1 : null;
      if (next === null) { return; }
      event.preventDefault();
      buttons[(next + buttons.length) % buttons.length].focus();
    };
    renderTheme();
  }

  function renderTheme() {
    var button = document.getElementById("theme");
    var choice = document.documentElement.getAttribute("data-theme-choice") || "auto";
    button.textContent = "";
    button.appendChild(svg(ICON[choice === "dark" ? "moon" : choice === "light" ? "sun" : "auto"]));
    button.appendChild(el("span", { class: "label", text: T("theme-" + choice) }));
    button.title = T("theme-switch");
    button.onclick = function () {
      var next = { auto: "light", light: "dark", dark: "auto" }[choice];
      try { localStorage.setItem("nasdepot.theme", next); } catch (e) { /* kept for this visit only */ }
      var dark = next === "dark" || (next === "auto" && window.matchMedia("(prefers-color-scheme: dark)").matches);
      document.documentElement.setAttribute("data-theme", dark ? "dark" : "light");
      document.documentElement.setAttribute("data-theme-choice", next);
      renderTheme();
    };
  }

  function go(view) {
    S.view = view;
    try { history.replaceState(null, "", "#" + view); } catch (e) { /* a frame may forbid it */ }
    renderNav();
    render();
    var stage = document.getElementById("stage");
    stage.scrollTop = 0;
    stage.focus({ preventScroll: true });
  }

  function page(eyebrow, title, lead, children) {
    var stage = document.getElementById("stage");
    stage.textContent = "";
    stage.appendChild(el("div", { class: "page" }, [
      el("header", { class: "page-head" }, [
        eyebrow ? el("p", { class: "eyebrow", text: eyebrow }) : null,
        el("h1", { text: title }),
        lead ? el("p", { class: "lead", text: lead }) : null
      ]),
      el("div", {}, children)
    ]));
  }

  function render() {
    var views = { start: viewStart, packages: viewPackages, share: viewShare, reach: viewReach, tokens: viewTokens, log: viewLog };
    (views[S.view] || viewStart)();
  }

  function refresh() {
    return api("state").then(function (data) {
      S.data = data;
      document.getElementById("version").textContent = "v" + data.version;
      renderNav();
      render();
    });
  }

  // --- Start ---------------------------------------------------------------------------

  function greeting() {
    var hour = new Date().getHours();
    return T(hour < 5 ? "greeting-night" : hour < 11 ? "greeting-morning" : hour < 18 ? "greeting-day" : "greeting-evening");
  }

  function ring(offered, waiting) {
    var total = offered + waiting;
    var radius = 62;
    var around = 2 * Math.PI * radius;
    var done = total ? around * offered / total : 0;
    var wait = total ? around * waiting / total : 0;
    var box = document.createElementNS(SVG, "svg");
    box.setAttribute("viewBox", "0 0 150 150");
    box.setAttribute("class", "ring");
    box.setAttribute("role", "img");
    box.setAttribute("aria-label", T("ring-label", { offered: offered, waiting: waiting }));
    function circle(cls, length, offset) {
      var c = document.createElementNS(SVG, "circle");
      c.setAttribute("cx", "75"); c.setAttribute("cy", "75"); c.setAttribute("r", String(radius));
      c.setAttribute("fill", "none"); c.setAttribute("stroke-width", "13"); c.setAttribute("stroke-linecap", "round");
      c.setAttribute("class", cls);
      c.setAttribute("transform", "rotate(-90 75 75)");
      if (length !== null) {
        c.setAttribute("stroke-dasharray", Math.max(length - (length > 14 ? 7 : 0), 0) + " " + around);
        c.setAttribute("stroke-dashoffset", String(-offset));
      }
      box.appendChild(c);
    }
    circle("track", null, 0);
    if (done) { circle("done", done, 0); }
    if (wait) { circle("wait", wait, done); }
    var number = document.createElementNS(SVG, "text");
    number.setAttribute("x", "75"); number.setAttribute("y", "80"); number.setAttribute("text-anchor", "middle");
    number.setAttribute("class", "ring-number");
    number.textContent = String(offered);
    var caption = document.createElementNS(SVG, "text");
    caption.setAttribute("x", "75"); caption.setAttribute("y", "101"); caption.setAttribute("text-anchor", "middle");
    caption.setAttribute("class", "ring-caption");
    caption.textContent = T("ring-caption");
    box.appendChild(number);
    box.appendChild(caption);
    return box;
  }

  function viewStart() {
    var d = S.data;
    var offered = d.released.filter(function (r) { return !r.withdrawn; }).length;
    var waiting = d.waiting.length;
    var headline = !d.running ? T("status-stopped")
      : offered + d.folder_files === 0 ? T("status-empty")
      : waiting ? T("status-waiting", { offered: offered + d.folder_files, waiting: waiting })
      : T("status-fine", { offered: offered + d.folder_files });
    var badges = el("div", { class: "badges" }, [
      el("span", { class: "badge " + (d.running ? "good" : "bad"), text: d.running ? T("badge-running") : T("badge-stopped") }),
      el("span", { class: "badge", text: T("badge-reach-" + d.settings.reach) }),
      !(d.landlock && d.seccomp) ? el("span", { class: "badge warn", text: T("badge-no-landlock"), title: T("badge-no-landlock-help") }) : null
    ]);
    var hero = el("section", { class: "panel hero" }, [
      ring(offered + d.folder_files, waiting),
      el("div", {}, [el("h1", { text: greeting() }), el("p", { class: "lead", text: headline }), badges])
    ]);
    var facts = el("div", { class: "facts" }, [
      fact(offered, T("fact-uploaded")),
      fact(d.folder_files, T("fact-folder")),
      fact(d.feeds.length, T("fact-groups"))
    ]);
    var steps = nextSteps();
    page(null, "", null, [
      hero,
      facts,
      el("section", { class: "section" }, [
        el("div", { class: "section-head" }, [el("h2", { text: T("next-title") })]),
        steps
      ])
    ]);
    // The page header stays empty on the start page; the greeting is in the hero.
    var head = document.querySelector(".page-head");
    if (head) { head.remove(); }
    checkPackageCenter();
  }

  function fact(number, label) {
    return el("div", { class: "panel fact" }, [
      el("div", { class: "fact-number", text: String(number) }),
      el("div", { class: "fact-label", text: label })
    ]);
  }

  function nextSteps() {
    var d = S.data;
    var steps = [];
    if (inDsm && S.feedsInDsm === false) {
      steps.push({ title: T("next-connect"), text: T("next-connect-text"), go: T("next-connect-go"), run: connectPackageCenter });
    }
    if (d.waiting.length) {
      steps.push({ title: T("next-waiting", { count: d.waiting.length }), text: T("next-waiting-text"), go: T("next-waiting-go"), amber: true, run: function () { go("packages"); } });
    }
    if (!d.released.length && !d.folder_files) {
      steps.push({ title: T("next-first"), text: T("next-first-text", { folder: "SPK" }), go: T("next-first-go"), run: function () { go("packages"); } });
    }
    if (d.settings.reach === "local") {
      steps.push({ title: T("next-reach"), text: T("next-reach-text"), go: T("next-reach-go"), run: function () { go("reach"); } });
    } else if (!d.feeds.length) {
      steps.push({ title: T("next-share"), text: T("next-share-text"), go: T("next-share-go"), run: function () { go("share"); } });
    }
    if (!steps.length) {
      return el("div", { class: "all-done" }, [
        svgColored(),
        el("div", {}, [el("h3", { text: T("next-none") }), el("p", { class: "muted", text: T("next-none-text") })])
      ]);
    }
    return el("div", { class: "steps" }, steps.slice(0, 3).map(function (step, index) {
      return el("button", { type: "button", class: "step" + (step.amber ? " amber" : ""), onclick: step.run }, [
        el("span", { class: "step-number", text: String(index + 1) }),
        el("h3", { text: step.title }),
        el("p", { text: step.text }),
        el("span", { class: "go", text: step.go + " →" })
      ]);
    }));
  }

  function svgColored() {
    var box = svg('<circle cx="12" cy="12" r="10" fill="#2fa67a" stroke="none"/><path d="m7.5 12.3 3 3 6-6.3" stroke="#fff" stroke-width="2.2"/>');
    return box;
  }

  // Whether Package Center on this NAS knows the source already.
  function checkPackageCenter() {
    if (!inDsm || S.feedsInDsm !== null) { return; }
    dsm("SYNO.Core.Package.Feed", "list", 1).then(function (data) {
      var mine = localFeed();
      S.feedsInDsm = (data.items || []).some(function (item) { return (item.feed || "").replace(/\/?$/, "/") === mine; });
      if (S.view === "start") { render(); }
    }, function () { S.feedsInDsm = true; });
  }

  function connectPackageCenter() {
    if (!inDsm) { toast(T("only-in-dsm"), true); return; }
    var entry = JSON.stringify({ name: "Smart NAS Depot", feed: localFeed() });
    dsm("SYNO.Core.Package.Feed", "add", 1, { list: entry }).then(function () {
      S.feedsInDsm = true;
      toast(T("connected"));
      render();
    }, fail);
  }

  // --- Packages ------------------------------------------------------------------------

  function viewPackages() {
    var d = S.data;
    var input = el("input", { type: "file", accept: ".spk", multiple: true, id: "file", onchange: function () { upload(Array.prototype.slice.call(input.files)); input.value = ""; } });
    var progress = el("div", { class: "progress", hidden: true }, [el("span", {})]);
    var drop = el("label", { class: "drop", for: "file" }, [
      svg(ILLUSTRATION),
      el("h2", { text: T("drop-title") }),
      el("p", { class: "muted", text: T("drop-text", { folder: "SPK" }) }),
      el("span", { class: "button quiet", text: T("drop-choose") }),
      progress,
      input
    ]);
    ["dragenter", "dragover"].forEach(function (name) {
      drop.addEventListener(name, function (event) { event.preventDefault(); drop.classList.add("over"); });
    });
    ["dragleave", "drop"].forEach(function (name) {
      drop.addEventListener(name, function (event) { event.preventDefault(); drop.classList.remove("over"); });
    });
    drop.addEventListener("drop", function (event) {
      upload(Array.prototype.slice.call(event.dataTransfer.files));
    });

    var waiting = d.waiting.length ? el("section", { class: "section" }, [
      el("div", { class: "section-head" }, [el("h2", { text: T("waiting-title") }), el("span", { class: "chip amber", text: String(d.waiting.length) })]),
      el("p", { class: "muted small", text: T("waiting-text") }),
      el("div", { class: "list", style: "margin-top:12px" }, d.waiting.map(waitingItem))
    ]) : null;

    var released = d.released.slice().sort(function (a, b) { return a.package.localeCompare(b.package) || b.added - a.added; });
    var offered = el("section", { class: "section" }, [
      el("div", { class: "section-head" }, [el("h2", { text: T("offered-title") })]),
      released.length ? el("div", { class: "list" }, released.map(releasedItem))
        : el("div", { class: "empty" }, [svg(ILLUSTRATION), el("p", { text: T("offered-empty") })]),
      d.folder_files ? el("p", { class: "muted small", style: "margin-top:12px", text: T("offered-folder", { count: d.folder_files, folder: "SPK" }) }) : null
    ]);

    page(T("nav-packages"), T("packages-title"), T("packages-lead"), [drop, waiting, offered]);
    S.progress = progress;
  }

  function meta(parts) {
    return el("div", { class: "item-meta" }, parts.filter(Boolean).map(function (part) { return el("span", { text: part }); }));
  }

  function waitingItem(held) {
    return el("div", { class: "item waiting" }, [
      el("div", { class: "glyph", text: initial(held.package) }),
      el("div", {}, [
        el("div", { class: "item-title", text: held.package + " " + held.version }),
        meta([held.archs.join(", "), bytes(held.size), T("waiting-from", { token: held.token }), date(held.uploaded)])
      ]),
      el("div", { class: "row" }, [
        el("button", { type: "button", class: "button small danger", text: T("reject"), onclick: function () {
          confirmThen(T("reject-title", { package: held.package }), T("reject-text"), T("reject"), "danger", function () {
            return act("reject", { package: held.package, version: held.version, sha256: held.sha256 });
          });
        } }),
        el("button", { type: "button", class: "button small good", text: T("approve"), onclick: function () {
          act("approve", { package: held.package, version: held.version, sha256: held.sha256 });
        } })
      ])
    ]);
  }

  function releasedItem(release) {
    var channel = release.channel !== "stable" ? el("span", { class: "chip", text: T("channel-" + release.channel) }) : null;
    var state = release.withdrawn ? el("span", { class: "chip coral", text: T("withdrawn") }) : null;
    var actions = release.withdrawn
      ? [el("button", { type: "button", class: "button small quiet", text: T("restore"), onclick: function () {
          act("unyank", { package: release.package, version: release.version });
        } })]
      : [
        channelSelect(release),
        el("button", { type: "button", class: "button small danger", text: T("withdraw"), onclick: function () { withdraw(release); } })
      ];
    return el("div", { class: "item" + (release.withdrawn ? " withdrawn" : "") }, [
      el("div", { class: "glyph" + (release.withdrawn ? "" : " released"), text: initial(release.package) }),
      el("div", {}, [
        el("div", { class: "item-title" }, [release.package + " " + release.version + " ", channel, state]),
        meta([release.archs.join(", "), bytes(release.size), date(release.added), release.withdrawn && release.reason ? release.reason : null])
      ]),
      el("div", { class: "row" }, actions)
    ]);
  }

  function channelSelect(release) {
    var select = el("select", { "aria-label": T("channel-label"), style: "width:auto;min-height:34px;padding:4px 10px" },
      ["stable", "beta", "canary"].map(function (name) {
        return el("option", { value: name, selected: release.channel === name, text: T("channel-" + name) });
      }));
    select.addEventListener("change", function () {
      act("move", { package: release.package, version: release.version, channel: select.value });
    });
    return select;
  }

  function withdraw(release) {
    var reason = el("input", { type: "text", id: "reason", maxlength: "200", placeholder: T("withdraw-reason-example") });
    var body = el("label", { class: "field", for: "reason" }, [T("withdraw-reason"), reason]);
    dialog(T("withdraw-title", { package: release.package, version: release.version }), T("withdraw-text"), body, [
      { label: T("cancel"), kind: "quiet" },
      { label: T("withdraw"), kind: "danger", run: function () {
        return act("yank", { package: release.package, version: release.version, reason: reason.value });
      } }
    ]);
  }

  // Does something, says what happened, and shows the new state.
  // `own` is the app's message, where the command's would speak of commands.
  function act(action, body, own) {
    return api(action, body).then(function (answer) {
      var said = own || (answer.message || "").replace(/^[✓✗–] ?/gm, "");
      if (said) { toast(said.split("\n")[0]); }
      return refresh();
    }).catch(function (error) { fail(error); throw error; });
  }

  // Sends files in pieces, then has them checked and added.
  function upload(files) {
    files = files.filter(function (file) { return /\.spk$/i.test(file.name); });
    if (!files.length) { toast(T("upload-only-spk"), true); return; }
    var bar = S.progress;
    var total = files.reduce(function (sum, file) { return sum + file.size; }, 0);
    var sent = 0;
    bar.hidden = false;
    function show() { bar.firstChild.style.width = Math.round(100 * sent / Math.max(total, 1)) + "%"; }
    var results = [];
    var chain = Promise.resolve();
    files.forEach(function (file) {
      chain = chain.then(function () {
        return api("upload-begin", { size: file.size }).then(function (begun) {
          var offset = 0;
          function next() {
            if (offset >= file.size) { return api("upload-end", { id: begun.id, channel: "stable" }); }
            var piece = file.slice(offset, offset + begun.chunk);
            return api("upload-chunk", piece, "&id=" + begun.id + "&offset=" + offset).then(function () {
              offset += piece.size; sent += piece.size; show();
              return next();
            });
          }
          return next().catch(function (error) {
            api("upload-cancel", { id: begun.id }).catch(function () {});
            throw error;
          });
        }).then(function (answer) {
          results.push({ name: file.name, added: answer.added, message: answer.message });
        }, function (error) {
          results.push({ name: file.name, added: false, message: error.message });
        });
      });
    });
    chain.then(function () {
      bar.hidden = true;
      var good = results.filter(function (r) { return r.added; });
      var refused = results.filter(function (r) { return !r.added; });
      if (refused.length) {
        var list = el("div", {}, refused.map(function (r) {
          return el("div", { class: "note coral", style: "margin-top:10px" }, [svg(ICON.info), el("div", {}, [
            el("strong", { text: r.name }), el("pre", { class: "text", text: r.message })
          ])]);
        }));
        dialog(T("upload-refused-title", { count: refused.length }), T("upload-refused-text"), list, [{ label: T("ok") }]);
      }
      if (good.length) { toast(T("upload-done", { count: good.length })); }
      return refresh();
    }).catch(fail);
  }

  // --- Sharing ---------------------------------------------------------------------------

  function viewShare() {
    var d = S.data;
    var base = sharedBase();
    var warning = !base ? el("div", { class: "note amber" }, [svg(ICON.info), el("div", {}, [
      el("p", { text: T("share-needs-reach") }),
      el("button", { type: "button", class: "button small quiet", style: "margin-top:10px", text: T("next-reach-go"), onclick: function () { go("reach"); } })
    ])]) : null;
    var name = el("input", { type: "text", id: "group", maxlength: "60", placeholder: T("group-example") });
    var create = el("form", { class: "panel row", onsubmit: function (event) {
      event.preventDefault();
      var value = slug(name.value);
      if (!value) { toast(T("group-name-needed"), true); return; }
      act("feed-create", { feed: value }, T("group-created", { group: value })).then(function () { name.value = ""; });
    } }, [
      el("label", { class: "field grow", for: "group" }, [T("group-new"), name]),
      el("button", { type: "submit", class: "button", style: "align-self:flex-end" }, [svg(ICON.plus), T("group-create")])
    ]);
    var groups = d.feeds.length ? d.feeds.map(function (feed) { return groupPanel(feed, base); })
      : [el("div", { class: "empty" }, [svg(ICON.share), el("p", { text: T("groups-empty") })])];
    page(T("nav-share"), T("share-title"), T("share-lead"), [
      warning,
      el("section", { class: "section" }, [create]),
      el("section", { class: "section" }, [
        el("div", { class: "section-head" }, [el("h2", { text: T("groups-title") })]),
        el("div", {}, groups)
      ])
    ]);
  }

  // Names in the program allow letters, digits and . _ - +.
  function slug(text) {
    return (text || "").trim().normalize("NFKD").replace(/[̀-ͯ]/g, "")
      .replace(/\s+/g, "-").replace(/[^A-Za-z0-9._+-]/g, "").replace(/^-+/, "").slice(0, 60);
  }

  function groupPanel(feed, base) {
    var names = S.data.released.filter(function (r) { return !r.withdrawn; })
      .map(function (r) { return r.package; })
      .filter(function (value, index, all) { return all.indexOf(value) === index && feed.packages.indexOf(value) < 0; });
    var adding = el("select", { "aria-label": T("group-add-package"), style: "width:auto;min-height:34px;padding:4px 10px" },
      [el("option", { value: "", text: T("group-add-package") })].concat(names.map(function (n) { return el("option", { value: n, text: n }); })));
    adding.addEventListener("change", function () {
      if (adding.value) { act("feed-add", { feed: feed.feed, packages: [adding.value] }, T("group-changed", { group: feed.feed })); }
    });
    var tags = el("div", { class: "tags" }, feed.packages.length ? feed.packages.map(function (p) {
      return el("span", { class: "chip" }, [p + " ", el("button", {
        type: "button", style: "border:0;background:none;padding:0 0 0 2px;color:inherit;font-weight:800",
        "aria-label": T("group-remove-package", { package: p }), text: "×",
        onclick: function () { act("feed-remove", { feed: feed.feed, packages: [p] }, T("group-changed", { group: feed.feed })); }
      })]);
    }) : [el("span", { class: "muted small", text: T("group-no-packages") })]);
    var keys = feed.keys.filter(function (key) { return !key.revoked; });
    var devices = el("div", { class: "devices" }, keys.length ? keys.map(function (key) {
      return el("div", { class: "device" }, [
        svg(ICON.nas),
        el("span", { class: "grow", text: key.name }),
        el("span", { class: "muted small", text: key.expires ? T("device-until", { date: date(key.expires) }) : T("device-forever") }),
        el("button", { type: "button", class: "button small danger", text: T("device-revoke"), onclick: function () {
          confirmThen(T("device-revoke-title", { device: key.name }), T("device-revoke-text"), T("device-revoke"), "danger", function () {
            return act("key-revoke", { feed: feed.feed, key: key.name }, T("device-revoked", { device: key.name }));
          });
        } })
      ]);
    }) : [el("p", { class: "muted small", text: T("devices-empty") })]);
    return el("div", { class: "panel" }, [
      el("div", { class: "group-head" }, [
        el("span", { class: "group-mark", text: initial(feed.feed) }),
        el("div", { class: "grow" }, [el("h3", { text: feed.feed }), el("p", { class: "muted small", text: T("group-summary", { packages: feed.packages.length, devices: keys.length }) })]),
        names.length ? adding : null,
        el("button", { type: "button", class: "button small", disabled: !base, onclick: function () { newDevice(feed, base); } }, [svg(ICON.plus), T("device-new")])
      ]),
      tags,
      devices
    ]);
  }

  function newDevice(feed, base) {
    var name = el("input", { type: "text", id: "device", maxlength: "60", placeholder: T("device-example") });
    var days = el("select", { id: "days" }, [
      el("option", { value: "", text: T("device-days-forever") }),
      el("option", { value: "30", text: T("device-days", { days: 30 }) }),
      el("option", { value: "365", text: T("device-days", { days: 365 }) })
    ]);
    var body = el("div", { class: "fields" }, [
      el("label", { class: "field", for: "device" }, [T("device-name"), name]),
      el("label", { class: "field", for: "days" }, [T("device-valid"), days])
    ]);
    dialog(T("device-title", { group: feed.feed }), T("device-text"), body, [
      { label: T("cancel"), kind: "quiet" },
      { label: T("device-create"), run: function () {
        var key = slug(name.value);
        if (!key) { toast(T("device-name-needed"), true); return false; }
        var request = { feed: feed.feed, key: key };
        if (days.value) { request.days = Number(days.value); }
        return api("key-create", request).then(function (answer) {
          showAddress(base + answer.path);
          refresh();
        });
      } }
    ]);
  }

  function showAddress(address) {
    setTimeout(function () {
      var row = el("div", { class: "address" }, [
        el("code", { text: address }),
        el("button", { type: "button", class: "button small", onclick: function () { copy(address); } }, [svg(ICON.copy), T("copy")])
      ]);
      var how = el("div", {}, [row, el("ol", { class: "howto" }, [
        el("li", { text: T("address-step-1") }),
        el("li", { text: T("address-step-2") }),
        el("li", { text: T("address-step-3") })
      ])]);
      dialog(T("address-title"), T("address-text"), how, [{ label: T("address-done") }]);
    }, 30);
  }

  // --- Reach -----------------------------------------------------------------------------

  function viewReach() {
    var d = S.data;
    var chosen = d.settings.reach;
    var host = location.hostname || "nas";
    var port = el("input", { type: "number", id: "port", min: "1024", max: "65535", value: String(d.port) });
    var url = el("input", { type: "url", id: "url", placeholder: "https://packages.example.com", value: d.settings.reach === "internet" ? (d.settings.public_url || "") : "" });
    var beta = el("select", { id: "beta" }, ["channel", "always", "never"].map(function (v) {
      return el("option", { value: v, selected: d.settings.beta === v, text: T("beta-" + v) });
    }));
    var details = el("div", { class: "panel" });
    var cards = [
      { id: "local", icon: "nas" },
      { id: "home", icon: "home" },
      { id: "internet", icon: "globe" }
    ].map(function (choice) {
      return el("button", { type: "button", class: "choice", "aria-pressed": String(chosen === choice.id), onclick: function () {
        chosen = choice.id;
        Array.prototype.forEach.call(document.querySelectorAll(".choice"), function (b) { b.setAttribute("aria-pressed", "false"); });
        this.setAttribute("aria-pressed", "true");
        fill();
      } }, [
        svg(ICON[choice.icon]),
        el("h3", { text: T("reach-" + choice.id) }),
        el("p", { text: T("reach-" + choice.id + "-text") }),
        el("span", { class: "tick", text: "✓ " + T("reach-chosen") })
      ]);
    });

    function homeUrl() { return "http://" + host + ":" + port.value; }

    function fill() {
      details.textContent = "";
      var fields = [el("label", { class: "field", for: "port" }, [T("port"), el("span", { class: "hint", text: T("port-hint") }), port])];
      if (chosen === "internet") {
        fields.unshift(el("label", { class: "field", for: "url" }, [T("internet-address"), el("span", { class: "hint", text: T("internet-address-hint") }), url]));
      }
      fields.push(el("label", { class: "field wide", for: "beta" }, [T("beta"), el("span", { class: "hint", text: T("beta-hint") }), beta]));
      details.appendChild(el("div", { class: "fields" }, fields));
      var explain = chosen === "home"
        ? el("div", { class: "note", style: "margin-top:18px" }, [svg(ICON.info), el("p", { text: T("reach-home-note", { address: homeUrl() }) })])
        : chosen === "internet"
          ? el("div", { class: "note amber", style: "margin-top:18px" }, [svg(ICON.info), el("div", {}, [
            el("p", { text: T("reach-internet-note") }),
            el("ol", { class: "howto" }, [el("li", { text: T("internet-step-1") }), el("li", { text: T("internet-step-2") }), el("li", { text: T("internet-step-3") })])
          ])])
          : el("div", { class: "note", style: "margin-top:18px" }, [svg(ICON.info), el("p", { text: T("reach-local-note") })]);
      details.appendChild(explain);
      var save = el("button", { type: "button", class: "button", text: T("save"), onclick: function () { saveReach(); } });
      var buttons = el("div", { class: "row", style: "margin-top:20px;justify-content:flex-end" }, [
        chosen === "internet" && inDsm ? el("button", { type: "button", class: "button quiet", text: T("proxy-create"), onclick: createProxy }) : null,
        save
      ]);
      details.appendChild(buttons);
    }

    function saveReach() {
      var body = { reach: chosen, port: Number(port.value), beta: beta.value, uploads: !!d.settings.uploads };
      if (chosen === "home") { body.public_url = homeUrl(); }
      if (chosen === "internet") { body.public_url = url.value.trim(); }
      return save(body);
    }

    function createProxy() {
      var address;
      try { address = new URL(url.value.trim()); } catch (e) { toast(T("internet-address-needed"), true); return; }
      if (address.protocol !== "https:") { toast(T("internet-https"), true); return; }
      var entry = {
        description: "Smart NAS Depot",
        proxy_connect_timeout: 60, proxy_read_timeout: 60, proxy_send_timeout: 60,
        proxy_http_version: 1, proxy_intercept_errors: false,
        frontend: { acl: null, fqdn: address.hostname, port: Number(address.port || 443), protocol: 1, https: { hsts: false } },
        backend: { fqdn: "localhost", port: Number(port.value), protocol: 0 },
        customize_headers: []
      };
      dsm("SYNO.Core.AppPortal.ReverseProxy", "create", 1, { entry: entry }).then(function () {
        toast(T("proxy-created", { address: address.hostname }));
      }, fail);
    }

    page(T("nav-reach"), T("reach-title"), T("reach-lead"), [
      el("div", { class: "choices" }, cards),
      el("section", { class: "section" }, [details])
    ]);
    fill();
  }

  // Saves settings; the service starts again with them, which takes a moment.
  function save(body) {
    return api("settings-save", body).then(function () {
      toast(T("saved"));
      var tries = 0;
      function wait() {
        tries += 1;
        return new Promise(function (done) { setTimeout(done, 1500); }).then(refresh).then(function () {
          if (!S.data.running && tries < 10) { return wait(); }
          return null;
        });
      }
      return wait();
    }, fail);
  }

  // --- For developers --------------------------------------------------------------------

  function viewTokens() {
    var d = S.data;
    var on = !!d.settings.uploads;
    var toggle = el("div", { class: "panel row" }, [
      el("div", { class: "grow" }, [el("h3", { text: T("uploads-title") }), el("p", { class: "muted small", text: T("uploads-text") })]),
      el("button", { type: "button", class: "button" + (on ? " danger" : ""), text: on ? T("uploads-off") : T("uploads-on"), onclick: function () {
        var body = { reach: d.settings.reach, port: d.port, beta: d.settings.beta, uploads: !on, public_url: d.settings.public_url || "" };
        save(body);
      } })
    ]);
    var list = el("div", { class: "list", style: "margin-top:12px" }, [el("div", { class: "loading" }, [el("span", { class: "dot" }), el("span", { class: "dot" }), el("span", { class: "dot" })])]);
    page(T("nav-developers"), T("tokens-title"), T("tokens-lead"), [
      toggle,
      el("section", { class: "section" }, [
        el("div", { class: "section-head" }, [
          el("h2", { text: T("tokens-list") }),
          el("button", { type: "button", class: "button small", disabled: !on, onclick: newToken }, [svg(ICON.plus), T("token-new")])
        ]),
        list
      ])
    ]);
    api("tokens").then(function (answer) {
      list.textContent = "";
      var live = answer.tokens.filter(function (t) { return !t.revoked && t.expires * 1000 > Date.now(); });
      if (!live.length) { list.appendChild(el("div", { class: "empty" }, [svg(ICON.tokens), el("p", { text: T("tokens-empty") })])); return; }
      live.forEach(function (token) {
        list.appendChild(el("div", { class: "item" }, [
          el("div", { class: "glyph", text: initial(token.name) }),
          el("div", {}, [
            el("div", { class: "item-title", text: token.name }),
            meta([token.rights.map(function (r) { return T("right-" + r); }).join(", "), token.packages.join(", "), T("device-until", { date: date(token.expires) })])
          ]),
          el("button", { type: "button", class: "button small danger", text: T("device-revoke"), onclick: function () {
            confirmThen(T("token-revoke-title", { name: token.name }), T("token-revoke-text"), T("device-revoke"), "danger", function () {
              return act("token-revoke", { name: token.name }, T("token-revoked", { name: token.name })).then(function () { viewTokens(); });
            });
          } })
        ]));
      });
    }, function (error) { list.textContent = ""; list.appendChild(el("p", { class: "muted", text: error.message })); });
  }

  function newToken() {
    var name = el("input", { type: "text", id: "token-name", maxlength: "60", placeholder: T("token-example") });
    var packages = el("input", { type: "text", id: "token-packages", placeholder: T("token-packages-example") });
    var rights = ["upload", "release", "yank"].map(function (r) {
      return el("label", { class: "row small", style: "gap:6px" }, [el("input", { type: "checkbox", value: r, checked: r === "upload" }), T("right-" + r)]);
    });
    var body = el("div", { class: "fields" }, [
      el("label", { class: "field", for: "token-name" }, [T("token-name"), name]),
      el("label", { class: "field", for: "token-packages" }, [T("token-packages"), el("span", { class: "hint", text: T("token-packages-hint") }), packages]),
      el("div", { class: "field" }, [T("token-rights"), el("div", { class: "row" }, rights)])
    ]);
    dialog(T("token-new"), T("token-text"), body, [
      { label: T("cancel"), kind: "quiet" },
      { label: T("token-create"), run: function () {
        var chosen = rights.map(function (l) { return l.firstChild; }).filter(function (i) { return i.checked; }).map(function (i) { return i.value; });
        var list = packages.value.split(/[\s,]+/).map(function (p) { return p === "*" ? p : slug(p); }).filter(Boolean);
        return api("token-create", { name: slug(name.value), rights: chosen, packages: list, days: 90 }).then(function (answer) {
          setTimeout(function () {
            var row = el("div", { class: "address" }, [el("code", { text: answer.token }),
              el("button", { type: "button", class: "button small", onclick: function () { copy(answer.token); } }, [svg(ICON.copy), T("copy")])]);
            dialog(T("token-shown-title"), T("token-shown-text"), row, [{ label: T("address-done") }]);
          }, 30);
          viewTokens();
        });
      } }
    ]);
  }

  function viewLog() {
    var box = el("pre", { class: "log", text: "…" });
    page(T("nav-developers"), T("log-title"), T("log-lead"), [
      el("div", { class: "row", style: "justify-content:flex-end;margin-bottom:12px" }, [
        el("button", { type: "button", class: "button small quiet", text: T("log-reload"), onclick: load })
      ]),
      box
    ]);
    function load() {
      api("log").then(function (answer) {
        box.textContent = answer.lines.length ? answer.lines.join("\n") : T("log-empty");
        box.scrollTop = box.scrollHeight;
      }, fail);
    }
    load();
  }

  // --- Start-up ----------------------------------------------------------------------------

  api("texts").then(function (answer) {
    S.texts = answer.texts;
    document.documentElement.lang = answer.language;
    document.title = T("title");
    return refresh();
  }).catch(function (error) {
    var stage = document.getElementById("stage");
    stage.textContent = "";
    stage.appendChild(el("div", { class: "page" }, [el("div", { class: "empty" }, [
      svg(ILLUSTRATION),
      el("h2", { text: S.texts["app-title"] || "Smart NAS Depot" }),
      el("p", { text: error.message || error.code })
    ])]));
  });
})();
