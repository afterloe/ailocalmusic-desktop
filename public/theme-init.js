;(() => {
  try {
    const skin = localStorage.getItem('ailocalmusic-skin') || 'teal'
    const mode = localStorage.getItem('ailocalmusic-theme-mode') || 'system'
    const dark =
      mode === 'dark' ||
      (mode === 'system' && window.matchMedia('(prefers-color-scheme: dark)').matches)
    const root = document.documentElement
    root.dataset.skin = skin
    root.dataset.theme = dark ? 'dark' : 'light'
    root.style.colorScheme = dark ? 'dark' : 'light'
  } catch {
    /* first paint falls back to the stylesheet defaults */
  }
})()
