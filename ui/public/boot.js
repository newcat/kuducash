/* eslint-disable @typescript-eslint/no-unused-vars -- ES5 has no optional catch binding */
/*
 * Applies the stored theme and density before the app loads, so the first paint already
 * has them (UX-DESIGN-SYSTEM 5.2, 6.1). Plain ES5: it runs before any bundle.
 */
;(function () {
  var root = document.documentElement
  var dark = false
  try {
    dark = !!(window.matchMedia && window.matchMedia('(prefers-color-scheme: dark)').matches)
  } catch (e) {
    dark = false
  }
  var theme = dark ? 'dark' : 'light'
  var density = 'comfortable'
  try {
    var prefs = JSON.parse(window.localStorage.getItem('kuducash.prefs.v1') || 'null')
    if (prefs && typeof prefs === 'object') {
      if (prefs.theme === 'light' || prefs.theme === 'dark') theme = prefs.theme
      if (prefs.density === 'compact') density = 'compact'
    }
  } catch (e) {
    // Unreadable storage keeps the defaults.
  }
  root.setAttribute('data-theme', theme)
  root.setAttribute('data-density', density)
})()
