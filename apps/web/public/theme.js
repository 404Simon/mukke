let stored = null;
try {
  stored = localStorage.getItem("mukke-theme");
} catch {}
if (stored === "dark" || (stored !== "light" && matchMedia("(prefers-color-scheme: dark)").matches)) {
  document.documentElement.classList.add("dark");
}
