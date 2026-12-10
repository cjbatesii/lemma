// Search the manual's headings and the first words under each, in the browser.
(function () {
  var q = document.getElementById("q"), hits = document.getElementById("hits"), index = null, sel = -1;
  function load(then) {
    if (index) return then();
    fetch("search-index.json").then(function (r) { return r.json(); }).then(function (j) { index = j; then(); });
  }
  function esc(s) { return s.replace(/[&<>"]/g, function (c) { return { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]; }); }
  function show() {
    var words = q.value.toLowerCase().split(/\s+/).filter(Boolean);
    if (!words.length) { hits.style.display = "none"; return; }
    var scored = [];
    index.forEach(function (e) {
      var t = e.t.toLowerCase(), x = e.x.toLowerCase(), s = 0;
      for (var i = 0; i < words.length; i++) {
        var w = words[i];
        if (t === w) s += 100; else if (t.split(/[ ,]+/).indexOf(w) >= 0) s += 40; else if (t.indexOf(w) >= 0) s += 15;
        else if (x.indexOf(w) >= 0) s += 3; else { s = 0; break; }
      }
      if (s) scored.push([s, e]);
    });
    scored.sort(function (a, b) { return b[0] - a[0]; });
    sel = -1;
    hits.innerHTML = scored.slice(0, 12).map(function (p) {
      return '<a href="' + p[1].u + '">' + esc(p[1].t) + "<small>" + esc(p[1].x) + "</small></a>";
    }).join("") || '<a>No matches</a>';
    hits.style.display = "block";
  }
  q.addEventListener("input", function () { load(show); });
  q.addEventListener("keydown", function (ev) {
    var links = hits.querySelectorAll("a[href]");
    if (ev.key === "ArrowDown" || ev.key === "ArrowUp") {
      sel = Math.max(0, Math.min(links.length - 1, sel + (ev.key === "ArrowDown" ? 1 : -1)));
      links.forEach(function (a, i) { a.classList.toggle("sel", i === sel); });
      ev.preventDefault();
    } else if (ev.key === "Enter" && links.length) {
      location.href = links[Math.max(sel, 0)].getAttribute("href");
    } else if (ev.key === "Escape") { hits.style.display = "none"; }
  });
  document.addEventListener("click", function (ev) { if (!hits.contains(ev.target) && ev.target !== q) hits.style.display = "none"; });
  document.addEventListener("keydown", function (ev) { if (ev.key === "/" && document.activeElement !== q) { q.focus(); ev.preventDefault(); } });
})();
