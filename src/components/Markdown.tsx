// แสดงคำอธิบายโปรเจกต์ / README: markdown (Modrinth, GitHub) หรือ HTML (CurseForge)
// ทุกอย่างผ่าน DOMPurify ก่อนแสดง ลิงก์ทั้งหมดเปิดในเบราว์เซอร์ภายนอก
import { useMemo } from "react";
import { marked } from "marked";
import DOMPurify from "dompurify";
import { openUrl } from "@tauri-apps/plugin-opener";

/** CurseForge ห่อลิงก์ภายนอกด้วย /linkout?remoteUrl=... */
function unwrapLinkout(href: string) {
  const m = href.match(/linkout\?remoteUrl=([^&]+)/);
  if (!m) return href;
  try {
    let url = decodeURIComponent(m[1]);
    if (url.includes("%3a") || url.includes("%3A")) url = decodeURIComponent(url);
    return url;
  } catch {
    return href;
  }
}

function resolve(url: string, base: string | undefined) {
  if (/^(https?:|data:|mailto:)/i.test(url) || url.startsWith("#")) return url;
  if (url.startsWith("//")) return `https:${url}`;
  if (!base) return url;
  try {
    return new URL(url, base).toString();
  } catch {
    return url;
  }
}

export function renderHtml(source: string, format: "markdown" | "html", base?: { raw?: string; html?: string }) {
  const html = format === "markdown" ? (marked.parse(source, { async: false, gfm: true }) as string) : source;
  const clean = DOMPurify.sanitize(html, {
    FORBID_TAGS: ["style", "form", "input", "button", "textarea", "select", "iframe", "video", "audio"],
    FORBID_ATTR: ["style", "class", "id"],
  });
  const tpl = document.createElement("template");
  tpl.innerHTML = clean;
  tpl.content.querySelectorAll("img").forEach((img) => {
    const src = resolve(img.getAttribute("src") ?? "", base?.raw).replace(/^http:\/\//i, "https://");
    img.setAttribute("src", src);
    img.setAttribute("loading", "lazy");
    img.setAttribute("referrerpolicy", "no-referrer");
    img.removeAttribute("srcset");
  });
  tpl.content.querySelectorAll("a").forEach((a) => {
    const href = a.getAttribute("href");
    if (href) a.setAttribute("href", resolve(unwrapLinkout(href), base?.html));
    a.removeAttribute("target");
  });
  return tpl.innerHTML;
}

export function Markdown({
  source,
  format = "markdown",
  rawBase,
  htmlBase,
}: {
  source: string;
  format?: "markdown" | "html";
  rawBase?: string;
  htmlBase?: string;
}) {
  const html = useMemo(
    () => renderHtml(source, format, { raw: rawBase, html: htmlBase }),
    [source, format, rawBase, htmlBase],
  );
  return (
    <div
      className="prose-mc"
      onClick={(e) => {
        const a = (e.target as HTMLElement).closest("a");
        if (!a) return;
        e.preventDefault();
        const href = a.getAttribute("href") ?? "";
        if (/^https?:\/\//i.test(href)) openUrl(href).catch(console.error);
      }}
      dangerouslySetInnerHTML={{ __html: html }}
    />
  );
}
