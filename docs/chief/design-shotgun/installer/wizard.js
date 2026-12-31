/* eslint-disable -- throwaway mockup, not part of the app */
// Draws one window of the NSIS wizard. Every position is the one of NSIS 3.13:
// the dialog resources of Contrib/UIs (modern.exe, modern_headerbmpr.exe) and of
// Modern UI 2 (Welcome.nsh, Finish.nsh), in dialog units, and Tauri's two own
// pages (reinstall.nsh, uninstall-confirm.nsh). System controls are imitations.
"use strict";

// Segoe UI 9 pt, as Windows measures it: [width, height] of the base unit.
const BASE = { 96: [7, 15], 144: [10, 25] };

function Wizard(dpi, dark) {
  const [bx, by] = BASE[dpi];
  const s = dpi / 96;
  const X = (u) => Math.round((u * bx) / 4);
  const Y = (u) => Math.round((u * by) / 8);
  const P = (px) => Math.round(px * s); // a size that only follows the DPI

  const el = (parent, cls, style, text) => {
    const node = document.createElement("div");
    node.className = cls;
    Object.assign(node.style, style);
    if (text !== undefined) node.textContent = text;
    parent.appendChild(node);
    return node;
  };
  const box = (parent, cls, x, y, w, h, text, more) =>
    el(parent, cls, { left: X(x) + "px", top: Y(y) + "px", width: X(w) + "px", height: Y(h) + "px", ...more }, text);
  const px = (parent, cls, left, top, width, height, text) =>
    el(parent, cls, { left: left + "px", top: top + "px", width: width + "px", height: height + "px" }, text);

  const toggle = (parent, kind, x, y, w, h, text, checked) => {
    const node = box(parent, "toggle " + kind + (checked ? " on" : ""), x, y, w, h);
    el(node, "mark", {});
    el(node, "label", {}, text);
    return node;
  };

  const art = (name) => `images/${name}-${dpi === 96 ? 100 : 150}.bmp`;

  // spec: { title, header: [title, subtitle], full, buttons: {back, next, cancel}, draw }
  return function draw(root, spec) {
    const cw = X(331), ch = Y(222);
    const win = el(root, "window" + (dark ? " dark" : ""), {
      width: cw + 2 + "px",
      font: `${P(12)}px "Segoe UI"`,
    });
    win.style.setProperty("--s", s); // Object.assign does not set custom properties
    const caption = el(win, "caption", { height: P(31) + "px" });
    const icon = el(caption, "icon", { width: P(16) + "px", height: P(16) + "px", marginLeft: P(8) + "px" });
    icon.style.backgroundImage = "url(../../../../src-tauri/icons/32x32.png)";
    el(caption, "text", { marginLeft: P(8) + "px" }, spec.title || "Installation de Playprint");
    for (const name of ["minimize", "maximize", "close"]) el(caption, "sys " + name, { width: P(46) + "px" });

    const client = el(win, "client", { width: cw + "px", height: ch + "px" });

    if (spec.full) {
      // Welcome and finish: the whole width, above the line of the buttons.
      const page = box(client, "full", 0, 0, 331, 193);
      const image = box(page, "bitmap", 0, 0, 109, 193);
      image.style.backgroundImage = `url(${art("side")})`;
      spec.draw({ page, box, toggle, X, Y, P, px, el });
    } else {
      box(client, "header", 0, 0, 332, 35);
      const mark = box(client, "bitmap", 231, 0, 100, 35);
      mark.style.backgroundImage = `url(${art("header")})`;
      box(client, "htitle", 10, 5, 215, 10, spec.header[0]);
      box(client, "hsub", 15, 16, 210, 16, spec.header[1]);
      box(client, "rule", 0, 35, 340, 0);
      const page = box(client, "inner", 15, 45, 300, 140);
      spec.draw({ page, box, toggle, X, Y, P, px, el });
    }

    // Branding text (bundle.copyright), over the line of the buttons.
    if (!spec.full) {
      box(client, "rule", 5, 193, 321, 0);
      const brand = box(client, "brand", 5, 188, 60, 9);
      el(brand, "", {}, "Playprint");
    } else {
      box(client, "rule", 0, 193, 340, 0);
    }

    const b = spec.buttons;
    const button = (x, state) => {
      if (!state) return;
      const [label, kind] = state.split("|");
      box(client, "button " + (kind || ""), x, 201, 50, 14, label);
    };
    button(166, b.back);
    button(216, b.next);
    button(273, b.cancel);

    // A message box of Windows, over the wizard.
    if (spec.message) {
      const m = spec.message;
      const dlg = el(win, "msg", { width: P(420) + "px" });
      const head = el(dlg, "caption", { height: P(31) + "px" });
      el(head, "text", { marginLeft: P(12) + "px" }, spec.title || "Installation de Playprint");
      el(head, "sys close", { width: P(46) + "px" });
      const body = el(dlg, "mbody", { padding: `${P(20)}px ${P(18)}px`, gap: P(12) + "px" });
      el(body, "msgicon " + m.icon, { width: P(32) + "px", height: P(32) + "px", font: `700 ${P(20)}px/${P(32)}px "Segoe UI"` }, m.icon === "stop" ? "×" : m.icon === "warn" ? "!" : "");
      el(body, "mtext", {}, m.text);
      const foot = el(dlg, "mfoot", { padding: `${P(10)}px ${P(14)}px`, gap: P(8) + "px" });
      m.buttons.forEach((label, i) => el(foot, "button static" + (i === 0 ? " primary" : ""), { width: P(86) + "px", height: P(24) + "px" }, label));
    }
    return win;
  };
}
