// Simplified half-bodice for the landing page demo (centre front on the left, units cm).
// Illustration only; the real drafting lives in the app (crates/pf-core/src/block.rs).
(function () {
  var ids = ["bust", "waist", "hip"];
  var paths = document.querySelectorAll("svg.piece, svg path.piece");
  function draw() {
    var v = {};
    ids.forEach(function (id) {
      v[id] = +document.getElementById(id).value;
      document.getElementById("o-" + id).textContent = v[id] + " cm";
    });
    // Half the body plus 5 cm of ease, shared between front and back: a quarter each.
    var b = v.bust / 4 + 2.5, w = v.waist / 4 + 2.5, h = v.hip / 4 + 2.5;
    var d = "M0,4 Q4,4 6.5,0 L17.5,3 C14,10 " + (b - 4) + ",16 " + b + ",24 L" + w + ",40 L" + h + ",60 L0,60 Z";
    paths.forEach(function (p) { p.setAttribute("d", d); });
  }
  ids.forEach(function (id) { document.getElementById(id).addEventListener("input", draw); });
  draw();

  // Show the installer that matches the visitor's system.
  var ua = navigator.userAgent, dl = document.getElementById("dl");
  var os = /Windows/.test(ua) ? "Windows" : /Mac/.test(ua) ? "Mac" : /Linux|X11/.test(ua) ? "Linux" : "";
  if (os && dl) { dl.textContent = "Download for " + os; }

  var still = window.matchMedia("(prefers-reduced-motion: reduce)").matches || !("IntersectionObserver" in window);
  if (still) { return; }
  document.documentElement.classList.add("anim");
  var io = new IntersectionObserver(function (es) {
    es.forEach(function (e) { if (e.isIntersecting) { e.target.classList.add("in"); io.unobserve(e.target); } });
  });
  document.querySelectorAll(".reveal").forEach(function (el) { io.observe(el); });
})();
