//! The YouTube in-page helper script and small JS bridge builders.

use tauri::Webview;

use crate::blocker::{self, BlockingMode};

pub const YOUTUBE_HELPER_JS: &str = concat!(
    include_str!("../../assets/js/helper/01-adblock.js"),
    "\n",
    include_str!("../../assets/js/helper/02-theme-nav.js"),
    "\n",
    include_str!("../../assets/js/helper/03-pip.js"),
    "\n",
    include_str!("../../assets/js/helper/04-shell.js"),
);

/// Live script pushing the redesigned blocking mode (`off` | `standard` | `aggressive`).
pub fn ad_mode_script(mode: BlockingMode) -> String {
    let name = mode.as_pref();
    format!(
        "(() => {{ try {{ sessionStorage.setItem('yip-ad-mode', '{name}'); }} catch (e) {{}} \
         try {{ if (typeof window.__yipSetAdMode === 'function') window.__yipSetAdMode('{name}'); }} \
         catch (e) {{}} }})();"
    )
}

/// Live script switching YouTube's theme cookie & root attributes.
pub fn theme_script(dark: bool) -> String {
    let live = if dark { "true" } else { "false" };
    format!(
        "(() => {{ try {{ window.__yipDesiredDark = {live}; \
         if (typeof window.__yipSetTheme === 'function') window.__yipSetTheme({live}); }} \
         catch (e) {{}} }})();"
    )
}

/// Syncs `maximized`, `panelOpen`, and `pipActive` flags into the page helper.
pub fn sync_flags_script(maximized: bool, panel_open: bool, pip_active: bool) -> String {
    format!(
        "(() => {{ \
         try {{ if (typeof window.__yipSetMaximized === 'function') window.__yipSetMaximized({maximized}); }} catch (e) {{}} \
         try {{ if (typeof window.__yipSetPanelOpen === 'function') window.__yipSetPanelOpen({panel_open}); }} catch (e) {{}} \
         try {{ if (typeof window.__yipSetPip === 'function') window.__yipSetPip({pip_active}); }} catch (e) {{}} \
         }})();"
    )
}

/// Injects (or clears) the cosmetic selector CSS from the loaded filter lists.
/// Must be called on the UI thread where the `thread_local!` engine lives.
pub fn inject_cosmetic_css(webview: &Webview, mode: BlockingMode, url: &str) {
    let script = if mode.page_ads() {
        match blocker::cosmetic_css(url) {
            Some(css) => {
                let encoded = serde_json::to_string(&css).unwrap_or_else(|_| "\"\"".to_owned());
                format!(
                    "(() => {{ const id='yip-adblock-cosmetic-list'; \
                     let s=document.getElementById(id); \
                     if (!s) {{ s=document.createElement('style'); s.id=id; \
                     (document.head||document.documentElement||document).appendChild(s); }} \
                     s.textContent={encoded}; }})();"
                )
            }
            None => "(() => { const s=document.getElementById('yip-adblock-cosmetic-list'); \
                 if (s) s.textContent=''; })();"
                .to_owned(),
        }
    } else {
        "(() => { const s=document.getElementById('yip-adblock-cosmetic-list'); \
         if (s) s.remove(); })();"
            .to_owned()
    };

    if let Err(err) = webview.eval(&script) {
        eprintln!("cosmetic css eval failed: {err}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ad_mode_script_sets_exact_mode() {
        assert!(ad_mode_script(BlockingMode::Off).contains("window.__yipSetAdMode('off')"));
        assert!(ad_mode_script(BlockingMode::Standard).contains("window.__yipSetAdMode('standard')"));
        assert!(ad_mode_script(BlockingMode::Aggressive).contains("window.__yipSetAdMode('aggressive')"));
    }

    #[test]
    fn theme_and_state_scripts_are_safe() {
        assert!(theme_script(true).contains("window.__yipSetTheme(true)"));
        assert!(theme_script(false).contains("window.__yipSetTheme(false)"));
        let sync = sync_flags_script(true, false, true);
        assert!(sync.contains("__yipSetMaximized(true)"));
        assert!(sync.contains("__yipSetPanelOpen(false)"));
        assert!(sync.contains("__yipSetPip(true)"));
    }

    #[test]
    fn helper_locks_shorts_and_uses_black_pip_backdrop() {
        assert!(YOUTUBE_HELPER_JS.contains("installShortsLockGuard"));
        assert!(YOUTUBE_HELPER_JS.contains("wrappedReplaceState"));
        assert!(YOUTUBE_HELPER_JS.contains("enforceLockedShortIdentity"));
        assert!(YOUTUBE_HELPER_JS.contains("html.yip-pip-shorts #shorts-inner-container"));
    }
}
